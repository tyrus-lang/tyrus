//! Shared code-generation lifecycle, scopes, LLVM types, and functions.

#![allow(
    clippy::obfuscated_if_else,
    reason = "boolean `then` keeps async continuation construction aligned with its suspension-site metadata"
)]

use super::*;
use tyrus_core::ast::{Expr, ExprKind, OnFailHandler, Stmt, StmtKind};
use tyrus_core::async_shapes::{
    async_expression_children, async_prefix_requires_storage, collect_await_expressions,
    collect_prefixes_before_await, expression_contains_await_span, first_await_expression,
    guarded_nested_condition_await, nested_condition_await,
};
use tyrus_core::async_types::{
    owned_copy_array_frame_method, owned_string_array_frame_method, owned_string_frame_method,
    static_string_array_frame_literal,
};
use tyrus_core::span::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AsyncLocalStorage {
    None,
    OwnedString,
    TrackedString,
    CopyArray,
    StaticStringArray,
    OwnedStringArray,
    TrackedCopyArray,
    TrackedStringArray,
    StaticObject,
    OwnedValue,
}

impl<'ctx> Codegen<'ctx> {
    pub fn new(
        context: &'ctx Context,
        module_name: &str,
        _optimize: bool,
        target: CompileTarget,
    ) -> Self {
        let module = context.create_module(module_name);
        let triple = if target.triple().is_empty() {
            TargetMachine::get_default_triple()
        } else {
            inkwell::targets::TargetTriple::create(target.triple())
        };
        module.set_triple(&triple);
        // Without a data layout LLVM falls back to defaults that disagree with
        // the platform ABI the runtime is compiled for: `i128` gets alignment
        // 8, so a `decimal` slot handed to a runtime function that writes a
        // 16-aligned `TyrusDecimal` through it is misaligned. That is undefined
        // behaviour, and the debug runtime aborts on it.
        // `Target::from_triple` answers only for a target that has been
        // registered, and nothing else in the compiler registers one: native
        // code is produced by handing the `.ll` file to clang, so no
        // `TargetMachine` was ever needed.
        let _ = inkwell::targets::Target::initialize_native(
            &inkwell::targets::InitializationConfig::default(),
        );
        inkwell::targets::Target::initialize_webassembly(
            &inkwell::targets::InitializationConfig::default(),
        );
        if let Ok(resolved) = Target::from_triple(&triple) {
            if let Some(machine) = resolved.create_target_machine(
                &triple,
                "",
                "",
                inkwell::OptimizationLevel::None,
                RelocMode::Default,
                CodeModel::Default,
            ) {
                module.set_data_layout(&machine.get_target_data().get_data_layout());
            }
        }

        let mut interfaces = tyrus_core::builtin_interfaces::builtin_interfaces();
        for interface in tyrus_core::cli::option_interfaces() {
            interfaces.insert(interface.name.to_string(), interface.fields);
        }
        interfaces.extend(tyrus_core::async_types::error_interfaces());
        for (ns_name, fields) in tyrus_core::crypto::crypto_namespace_interface_fields() {
            interfaces.entry(ns_name).or_insert(fields);
        }
        interfaces
            .entry("DigestStream".to_string())
            .or_insert_with(tyrus_core::crypto::digest_stream_methods);
        Self {
            context,
            module,
            builder: context.create_builder(),
            vars: vec![HashMap::new()],
            var_concrete_types: vec![HashMap::new()],
            non_zero_vars: vec![HashSet::new()],
            narrowed_paths: vec![HashSet::new()],
            owned_closure_vars: vec![HashSet::new()],
            owned_closure_drop_fns: vec![HashMap::new()],
            owned_native_vars: vec![HashMap::new()],
            optional_chain_depth: 0,
            for_index_hint: None,
            pending_owned_native_results: Vec::new(),
            async_capture_param_count: 0,
            pending_owned_native_guard: Vec::new(),
            pending_conditionally_owned_results: Vec::new(),
            conditionally_owned_vars: vec![HashMap::new()],
            mutable_string_ownership: vec![HashMap::new()],
            string_array_ownership: vec![HashMap::new()],
            pending_closure_drop_fn: None,
            contained_arrays: tyrus_core::escape_analysis::ContainedArrays::default(),
            constant_global_arrays: tyrus_core::escape_analysis::ConstantGlobalArrays::default(),
            checked_indexes: tyrus_core::bounds_check::CheckedIndexes::default(),
            confined_closures: tyrus_core::escape_analysis::ConfinedClosures::default(),
            confined_closure_pending: false,
            closure_env_on_stack: false,
            stack_array_pending: false,
            array_literal_on_stack: false,
            fns: HashMap::new(),
            fn_signatures: HashMap::new(),
            extension_methods: Vec::new(),
            behavior_targets: HashMap::new(),
            fn_owned_returns: HashSet::new(),
            for_of_iterable_cleanups: Vec::new(),
            interned_strings: std::cell::RefCell::new(HashMap::new()),
            fn_conditionally_owned_returns: HashSet::new(),
            fn_throws: HashMap::new(),
            next_assert_throws_id: 0,
            async_functions: HashSet::new(),
            fn_param_metadata: HashMap::new(),
            generic_fns: HashMap::new(),
            generic_specializations: HashMap::new(),
            type_substitutions: Vec::new(),
            return_types: Vec::new(),
            async_results: Vec::new(),
            async_temporaries_tracked: 0,
            async_frame_slots: Vec::new(),
            async_frame_string_ownership: Vec::new(),
            async_frame_tracked_copy_arrays: Vec::new(),
            async_frame_string_array_ownership: Vec::new(),
            async_frame_owned_values: Vec::new(),
            async_frame_owned_initialization: Vec::new(),
            async_frame_local_storage: Vec::new(),
            async_await_values: Vec::new(),
            async_prescan_types: HashMap::new(),
            type_aliases: HashMap::new(),
            native_layout_interfaces: interfaces.keys().cloned().collect(),
            interfaces,
            declared_interfaces: HashMap::new(),
            enums: tyrus_core::builtin_interfaces::builtin_enums(),
            arrow_fn_count: 0,
            main_block: None,
            validation_depth: 0,
            loop_stack: Vec::new(),
            break_targets: Vec::new(),
            deferred_scopes: vec![Vec::new()],
            finally_scopes: Vec::new(),
            async_finally_completion_scopes: Vec::new(),
            async_catch_cleanup_scopes: Vec::new(),
            catch_context_restores: Vec::new(),
            catch_error_owned_slots: Vec::new(),
            validation_cleanup_scopes: Vec::new(),
            env_startup: None,
            worker_threads: None,
            env_var_types: HashMap::new(),
            env_validation_mode: false,
            validation_target_path: Vec::new(),
            topic_values: Vec::new(),
            target,
        }
    }

    pub fn set_env_schema(&mut self, schema: &tyrus_core::env::EnvSchema) {
        self.set_env_schema_with_init(
            schema,
            super::EnvInit::File {
                path: schema.env_file.clone(),
            },
        );
    }

    /// Bake `runtime.workerThreads` into the program.
    ///
    /// The value has to travel inside the binary rather than being read from
    /// `tyrus.json` at startup: a compiled program is expected to run without
    /// its project directory next to it.
    pub fn set_worker_threads(&mut self, threads: u32) {
        self.worker_threads = Some(threads);
    }

    pub fn set_sealed_env_schema(
        &mut self,
        schema: &tyrus_core::env::EnvSchema,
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
        schema: &tyrus_core::env::EnvSchema,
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
        self.narrowed_paths.push(HashSet::new());
        self.owned_closure_vars.push(HashSet::new());
        self.owned_closure_drop_fns.push(HashMap::new());
        self.owned_native_vars.push(HashMap::new());
        self.conditionally_owned_vars.push(HashMap::new());
        self.mutable_string_ownership.push(HashMap::new());
        self.string_array_ownership.push(HashMap::new());
        self.deferred_scopes.push(Vec::new());
    }
    pub(super) fn pop_scope(&mut self) {
        if !self.current_block_terminated() {
            self.emit_deferred_finalizers_in_current_scope(ScopeExitReason::Normal)
                .expect("internal: validated deferred finalizer failed during code generation");
            let _ =
                self.emit_owned_closure_cleanups_in_scope(self.owned_closure_vars.len() - 1, None);
            self.emit_owned_native_cleanups_in_scope(self.owned_native_vars.len() - 1, None);
            self.emit_conditionally_owned_cleanups_in_scope(
                self.conditionally_owned_vars.len() - 1,
                None,
            );
            self.emit_mutable_string_ownership_cleanups_in_scope(
                self.mutable_string_ownership.len() - 1,
                None,
            );
            self.emit_string_array_ownership_cleanups_in_scope(
                self.string_array_ownership.len() - 1,
                None,
            );
        }
        self.vars.pop();
        self.var_concrete_types.pop();
        self.non_zero_vars.pop();
        self.narrowed_paths.pop();
        self.owned_closure_vars.pop();
        self.owned_closure_drop_fns.pop();
        self.owned_native_vars.pop();
        self.conditionally_owned_vars.pop();
        self.mutable_string_ownership.pop();
        self.string_array_ownership.pop();
        self.deferred_scopes.pop();
    }

    pub(super) fn store_var(&mut self, name: &str, ptr: PointerValue<'ctx>, ty: Type) {
        if let Some(scope) = self.vars.last_mut() {
            scope.insert(name.to_string(), (ptr, ty));
        }
    }

    pub(super) fn mark_owned_closure(&mut self, name: &str) {
        if let Some(scope) = self.owned_closure_vars.last_mut() {
            scope.insert(name.to_string());
        }
        if let Some(drop) = self.pending_closure_drop_fn.take() {
            if let Some(scope) = self.owned_closure_drop_fns.last_mut() {
                scope.insert(name.to_string(), drop);
            }
        }
    }

    /// Marks a closure received from a call (not built here) as owned by this
    /// scope, with no static destructor: its destructor is not known at this
    /// site — the call could return any of several closures — so cleanup reads
    /// it from the environment header instead. Only used for a binding the
    /// escape analysis proved is never aliased or escapes, so this is its one
    /// owner and it is dropped exactly once.
    pub(super) fn mark_owned_dynamic_closure(&mut self, name: &str) {
        if let Some(scope) = self.owned_closure_vars.last_mut() {
            scope.insert(name.to_string());
        }
    }

    /// Whether `name` is a closure this scope, or an enclosing one, owns a
    /// reference to — as opposed to a parameter or other borrow.
    pub(super) fn is_owned_closure_binding(&self, name: &str) -> bool {
        self.owned_closure_vars
            .iter()
            .any(|scope| scope.contains(name))
    }

    /// Whether an argument is a closure produced only to be passed — an inline
    /// arrow or a call result — as opposed to a name that some binding owns. A
    /// temporary carries a reference the callee will not release, so the caller
    /// releases it after the call; a named closure is left to its owner.
    pub(super) fn is_temporary_closure_argument(&self, argument: &Expr, param_type: &Type) -> bool {
        matches!(
            transparent_codegen_type(&self.resolve_type(param_type)),
            Type::Function { .. }
        ) && matches!(
            argument.kind(),
            ExprKind::ArrowFn { .. }
                | ExprKind::FnCall { .. }
                | ExprKind::MethodCall { .. }
                | ExprKind::CallValue { .. }
        )
    }

    /// A closure value's environment pointer — the field the runtime's
    /// retain and release act on.
    fn closure_environment(&self, value: BasicValueEnum<'ctx>) -> PointerValue<'ctx> {
        self.builder
            .build_extract_value(value.into_struct_value(), 1, "closure.env")
            .unwrap()
            .into_pointer_value()
    }

    /// Drops one owner's reference to a closure's environment. The runtime
    /// decrements the count and tears the environment down only when the last
    /// owner releases it; a null environment — a closure with no captures — is a
    /// no-op there, so no guard is emitted here.
    pub(super) fn emit_closure_release(
        &mut self,
        value: BasicValueEnum<'ctx>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let environment = self.closure_environment(value);
        let release = self.declare_libc_fn("tyrus_closure_release", &[pointer.into()], None);
        self.builder
            .build_call(release, &[environment.into()], "")
            .unwrap();
        Ok(())
    }

    /// Records another owner of a closure's environment. Emitted where a closure
    /// value is copied into a second owner — an alias, a capture, a store — so
    /// that owner's later release does not free an environment the original
    /// still holds.
    pub(super) fn emit_closure_retain(&mut self, value: BasicValueEnum<'ctx>) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let environment = self.closure_environment(value);
        let retain = self.declare_libc_fn("tyrus_closure_retain", &[pointer.into()], None);
        self.builder
            .build_call(retain, &[environment.into()], "")
            .unwrap();
    }

    /// Frees the `string` a `catch` binding holds, but only when the bit the
    /// thrower set says the value is an allocation — see `thrown_value_is_owned`.
    /// A catch site can be reached by several `throw`s up the call stack, not
    /// all of them owned, so this is a runtime branch rather than a static
    /// decision.
    pub(super) fn emit_conditional_catch_string_release(
        &mut self,
        fn_val: FunctionValue<'ctx>,
        owned_slot: PointerValue<'ctx>,
        error_slot: PointerValue<'ctx>,
    ) -> Result<(), String> {
        let owned = self
            .builder
            .build_load(self.context.bool_type(), owned_slot, "catch.err.owned")
            .unwrap()
            .into_int_value();
        let free_bb = self.context.append_basic_block(fn_val, "catch.err.free");
        let done_bb = self.context.append_basic_block(fn_val, "catch.err.done");
        self.builder
            .build_conditional_branch(owned, free_bb, done_bb)
            .unwrap();

        self.builder.position_at_end(free_bb);
        // The whole value, not its pointer: a thrown message's allocation
        // begins before its text, and how many references are left is recorded
        // there. The bit loaded above still decides *whether* this catch owns
        // what it caught — that question is genuinely dynamic here, since a
        // catch site can be reached by several `throw`s, not all of them owned.
        let value = self
            .builder
            .build_load(self.string_abi_type(), error_slot, "catch.err.value")
            .unwrap()
            .into_struct_value();
        self.emit_string_release(value)?;
        self.builder.build_unconditional_branch(done_bb).unwrap();

        self.builder.position_at_end(done_bb);
        Ok(())
    }

    pub(super) fn emit_conditional_catch_error_release(
        &mut self,
        fn_val: FunctionValue<'ctx>,
        owned_slot: PointerValue<'ctx>,
        error_slot: PointerValue<'ctx>,
    ) -> Result<(), String> {
        let owned = self
            .builder
            .build_load(self.context.bool_type(), owned_slot, "catch.error.owned")
            .unwrap()
            .into_int_value();
        let release = self.context.append_basic_block(fn_val, "catch.error.free");
        let completed = self.context.append_basic_block(fn_val, "catch.error.done");
        self.builder
            .build_conditional_branch(owned, release, completed)
            .unwrap();
        self.builder.position_at_end(release);
        self.emit_async_drop_value_in_place(fn_val, error_slot, &Type::Named("Error".to_string()))?;
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(completed).unwrap();
        }
        self.builder.position_at_end(completed);
        Ok(())
    }

    fn emit_owned_closure_cleanups_in_scope(
        &mut self,
        scope_index: usize,
        exclude: Option<&str>,
    ) -> Result<(), String> {
        let names = self.owned_closure_vars[scope_index]
            .iter()
            .filter(|name| exclude != Some(name.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        for name in names {
            let Some((slot, ty)) = self.vars[scope_index].get(&name).cloned() else {
                continue;
            };
            let value = self
                .builder
                .build_load(self.llvm_type(&ty), slot, "closure.cleanup")
                .map_err(|error| error.to_string())?;
            if let Some(drop) = self.owned_closure_drop_fns[scope_index].get(&name).copied() {
                // An async closure's environment has no reference-count header —
                // its lifetime is managed by the async machinery — so its
                // destructor is called directly, as it was before reference
                // counting.
                let environment = self.closure_environment(value);
                self.builder
                    .build_call(drop, &[environment.into()], "")
                    .unwrap();
            } else {
                // A synchronous closure is released by reference count: the
                // runtime tears its environment down only when the last owner
                // lets go, so a closure aliased into several bindings is freed
                // exactly once. Calling its destructor directly, bypassing the
                // count, would free it while an alias still held it.
                self.emit_closure_release(value)?;
            }
        }
        Ok(())
    }

    /// Releases everything the live scopes own, `exclude` aside.
    ///
    /// Separate from [`Self::emit_owned_closure_cleanups`] because that one also
    /// unwinds the catch contexts, which is right when leaving the function and
    /// wrong when throwing: a `throw` needs the handler it is about to reach to
    /// still be installed. Calling the wrong one made every `catch` in reach of
    /// a `throw` stop catching.
    pub(super) fn emit_owned_value_cleanups(
        &mut self,
        exclude: Option<&str>,
    ) -> Result<(), String> {
        self.emit_owned_value_cleanups_to_depth(0, exclude)
    }

    /// Whether code is currently being emitted into the module's `main`
    /// function. Scope 0 is the module-global scope and only `main` may
    /// release what it owns; helper functions must not (see
    /// `emit_owned_value_cleanups_to_depth`).
    fn current_emitting_function_is_main(&self) -> bool {
        self.builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .is_some_and(|function| function.get_name().to_str() == Ok("main"))
    }

    /// Releases what the scopes at or above `depth` own.
    ///
    /// A `return` or a `throw` leaves every scope, so they unwind to zero. A
    /// `break` or a `continue` leaves only the scopes inside its loop: unwinding
    /// further would release the loop's own bindings — a `for` counter among
    /// them — while the loop is still running.
    pub(super) fn emit_owned_value_cleanups_to_depth(
        &mut self,
        depth: usize,
        exclude: Option<&str>,
    ) -> Result<(), String> {
        // Scope 0 is the module-global scope: the `main` function owns and
        // releases the module globals there (via `finish_main`). Any other
        // function must only release what its own scopes hold — unwinding to
        // scope 0 from a helper would free module globals it does not own,
        // leaving them dangling for `main` (double-free), and in the REPL
        // that also frees globals the persistent session still needs.
        let floor = if self.current_emitting_function_is_main() {
            depth
        } else {
            depth.max(1)
        };
        for scope_index in (floor..self.owned_closure_vars.len()).rev() {
            self.emit_owned_closure_cleanups_in_scope(scope_index, exclude)?;
        }
        for scope_index in (floor..self.owned_native_vars.len()).rev() {
            self.emit_owned_native_cleanups_in_scope(scope_index, exclude);
        }
        for scope_index in (floor..self.conditionally_owned_vars.len()).rev() {
            self.emit_conditionally_owned_cleanups_in_scope(scope_index, exclude);
        }
        for scope_index in (floor..self.mutable_string_ownership.len()).rev() {
            self.emit_mutable_string_ownership_cleanups_in_scope(scope_index, exclude);
        }
        for scope_index in (floor..self.string_array_ownership.len()).rev() {
            self.emit_string_array_ownership_cleanups_in_scope(scope_index, exclude);
        }
        Ok(())
    }

    pub(super) fn emit_owned_closure_cleanups(
        &mut self,
        exclude: Option<&str>,
    ) -> Result<(), String> {
        self.emit_owned_value_cleanups(exclude)?;
        for (catch_top, previous, _) in self.catch_context_restores.iter().rev() {
            self.builder.build_store(*catch_top, *previous).unwrap();
        }
        Ok(())
    }

    /// The scope depth a throw unwinds to: the innermost `try` active in the
    /// function being emitted, or zero when there is none and the throw really
    /// does leave the function.
    ///
    /// `catch_context_restores` is not swapped at a function boundary, so a
    /// closure body emitted inside a `try` still sees the enclosing function's
    /// entry — but `owned_native_vars` *is* swapped, so that depth is past the
    /// end of this function's scopes. A depth that cannot name a scope here
    /// cannot be describing this function, and the throw is treated as leaving
    /// it.
    pub(super) fn enclosing_catch_scope_depth(&self) -> usize {
        self.catch_context_restores
            .last()
            .map(|(_, _, depth)| *depth)
            .filter(|depth| *depth < self.owned_native_vars.len())
            .unwrap_or(0)
    }

    /// Releases temporaries and bindings in the scopes a recoverable native
    /// error abandons before it jumps to the nearest catch context. Ownership
    /// outside that try boundary remains live for code that continues after
    /// the catch.
    pub(super) fn emit_recoverable_runtime_error_cleanups(&mut self) -> Result<(), String> {
        self.emit_pending_owned_native_result_cleanup();
        let catch_scope_depth = self
            .catch_context_restores
            .last()
            .map(|(_, _, depth)| *depth)
            .unwrap_or(0);
        self.emit_owned_value_cleanups_to_depth(catch_scope_depth, None)
    }

    /// Releases a value under its plan. The single place ownership turns into
    /// `free`, so a plan can never be silently ignored.
    pub(super) fn emit_owned_native_release(
        &mut self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        plan: &ReleasePlan,
    ) {
        match plan {
            ReleasePlan::Deep => self.emit_owned_native_value_free(value, ty),
            ReleasePlan::Buffer => self.emit_owned_native_buffer_free(value),
            ReleasePlan::Value => {
                // A string releases through the ownership bit it carries; a box
                // or handle is a plain allocation.
                if self.is_string_value(value) {
                    self.emit_string_release(value.into_struct_value())
                        .expect("releasing an owned string is always emittable");
                } else {
                    let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                    let free = self.declare_libc_fn("free", &[pointer.into()], None);
                    self.builder
                        .build_call(free, &[value.into_pointer_value().into()], "")
                        .unwrap();
                }
            }
            ReleasePlan::Fields(plans) => {
                let resolved = self.resolve_type(ty);
                let fields = match transparent_codegen_type(&resolved) {
                    Type::Named(name) => self.interfaces.get(name).cloned(),
                    Type::Object(fields) => Some(fields.clone()),
                    _ => None,
                };
                let Some(fields) = fields else {
                    return;
                };
                for (index, field_plan) in plans.clone() {
                    let Some(field) = fields.get(index) else {
                        continue;
                    };
                    let field_type = self.resolve_type(&field_storage_type(field));
                    let field_value = self
                        .builder
                        .build_extract_value(
                            value.into_struct_value(),
                            index as u32,
                            "native.cleanup.field",
                        )
                        .unwrap();
                    self.emit_owned_native_release(field_value, &field_type, &field_plan);
                }
            }
            ReleasePlan::ArrayElements(indices) => {
                let resolved = self.resolve_type(ty);
                let Type::Array(element) = transparent_codegen_type(&resolved) else {
                    return;
                };
                let element = element.clone();
                let element_type = self.llvm_type(&element);
                let usize_type = self.usize_type();
                let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                let data = self
                    .builder
                    .build_extract_value(value.into_struct_value(), 0, "native.cleanup.array.data")
                    .unwrap()
                    .into_pointer_value();
                for &index in indices {
                    let offset = usize_type.const_int(index as u64, false);
                    let slot = unsafe {
                        self.builder
                            .build_gep(element_type, data, &[offset], "native.cleanup.array.slot")
                            .unwrap()
                    };
                    let element_value = self
                        .builder
                        .build_load(element_type, slot, "native.cleanup.array.element")
                        .unwrap();
                    self.emit_owned_native_release(element_value, &element, &ReleasePlan::Deep);
                }
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[data.into()], "").unwrap();
            }
            ReleasePlan::Box(inner_plan) => {
                let resolved = self.resolve_type(ty);
                let Type::Optional(inner_ty) = transparent_codegen_type(&resolved) else {
                    return;
                };
                let inner_ty = inner_ty.clone();
                let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                let source = value.into_pointer_value();
                // An absent `Optional` box is a null pointer (e.g. `.exec()` finding no
                // match), not an empty allocation — loading through it or freeing it
                // unconditionally is a null-pointer dereference, not a no-op.
                let is_null = self
                    .builder
                    .build_is_null(source, "native.cleanup.box.is_null")
                    .unwrap();
                let function = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .unwrap();
                let free_block = self
                    .context
                    .append_basic_block(function, "native.cleanup.box.present");
                let done_block = self
                    .context
                    .append_basic_block(function, "native.cleanup.box.done");
                self.builder
                    .build_conditional_branch(is_null, done_block, free_block)
                    .unwrap();
                self.builder.position_at_end(free_block);
                let inner_value = self
                    .builder
                    .build_load(
                        self.llvm_type(&inner_ty),
                        source,
                        "native.cleanup.box.inner",
                    )
                    .unwrap();
                self.emit_owned_native_release(inner_value, &inner_ty, inner_plan);
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[source.into()], "").unwrap();
                self.builder.build_unconditional_branch(done_block).unwrap();
                self.builder.position_at_end(done_block);
            }
        }
    }

    /// Frees a raw pointer directly, with no regard for what it points to. For
    /// releasing a header — a box, an environment — whose contents a caller has
    /// already accounted for on its own terms; not for a value whose type
    /// should decide how it is released, which is what `ReleasePlan` is for.
    pub(super) fn emit_pointer_free(&mut self, pointer_value: PointerValue<'ctx>) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[pointer_value.into()], "")
            .unwrap();
    }

    /// Frees an array's data buffer and nothing else.
    ///
    /// The elements are left untouched, which is what makes this correct for a
    /// literal of static strings and wrong for one of allocated strings — the
    /// caller's [`ReleasePlan`] is what tells the two apart.
    pub(super) fn emit_owned_native_buffer_free(&mut self, value: BasicValueEnum<'ctx>) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let data = self
            .builder
            .build_extract_value(value.into_struct_value(), 0, "native.cleanup.buffer")
            .unwrap()
            .into_pointer_value();
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder.build_call(free, &[data.into()], "").unwrap();
    }

    pub(super) fn emit_owned_native_value_free(&mut self, value: BasicValueEnum<'ctx>, ty: &Type) {
        if self.async_owned_value_supported(ty) {
            if let Some(function) = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
            {
                // At the top of the function, not here: this runs once per
                // *value released*, so inside a loop it is a stack allocation
                // per iteration. Two of these in a two-million-iteration loop
                // is sixty-four megabytes against a thread's eight.
                let slot = self
                    .entry_alloca(self.llvm_type(ty), "native.cleanup.owned")
                    .unwrap();
                self.builder.build_store(slot, value).unwrap();
                self.emit_async_drop_value_in_place(function, slot, ty)
                    .expect("internal: supported native owned value has no drop glue");
                return;
            }
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let object_fields = match transparent_codegen_type(ty) {
            Type::Named(name) if name != "DigestStream" => self.interfaces.get(name).cloned(),
            Type::Object(fields) => Some(fields.clone()),
            _ => None,
        };
        if let Some(fields) = object_fields {
            let object = value.into_struct_value();
            for (index, field) in fields.iter().enumerate() {
                let field_type = self.resolve_type(&field_storage_type(field));
                if !matches!(transparent_codegen_type(&field_type), Type::Str) {
                    continue;
                }
                let field_value = self
                    .builder
                    .build_extract_value(object, index as u32, "native.cleanup.object.field")
                    .unwrap()
                    .into_struct_value();
                self.emit_string_release(field_value)
                    .expect("releasing a native object's string field is always emittable");
            }
            return;
        }
        if let Type::Array(element) = transparent_codegen_type(ty) {
            if !element.is_copy() {
                let slot = self
                    .entry_alloca(self.llvm_type(ty), "native.cleanup.owned.array")
                    .expect("owned arrays are released inside a function");
                self.builder.build_store(slot, value).unwrap();
                let drop_element = self
                    .emit_async_array_element_drop(element)
                    .expect("supported owned array elements have drop glue");
                let element_size = self
                    .llvm_type(element)
                    .size_of()
                    .expect("owned array elements are sized");
                let drop_contents = self.declare_libc_fn(
                    "tyrus_array_drop_owned_contents",
                    &[
                        pointer.into(),
                        self.context.i64_type().into(),
                        pointer.into(),
                    ],
                    None,
                );
                self.builder
                    .build_call(
                        drop_contents,
                        &[
                            slot.into(),
                            element_size.into(),
                            drop_element.as_global_value().as_pointer_value().into(),
                        ],
                        "native.cleanup.owned.array",
                    )
                    .unwrap();
                return;
            }
        }
        let allocation = match transparent_codegen_type(ty) {
            // `Type::Regex` is represented identically to `Type::Str` — its
            // own formatted `/pattern/flags` string — so a `Regex` binding
            // frees exactly the same way, through the ownership bit.
            Type::Str | Type::Regex => {
                self.emit_string_release(value.into_struct_value())
                    .expect("releasing a native string result is always emittable");
                return;
            }
            Type::Array(element) if element.is_copy() => self
                .builder
                .build_extract_value(value.into_struct_value(), 0, "native.cleanup.data")
                .unwrap()
                .into_pointer_value(),
            // The synchronous half of what the async frame's drop glue does for
            // a router. It is the same missing release, and the synchronous
            // form only looked healthy: a router built in `main` sits in a
            // stack slot still live at `exit`, so the pointer stays reachable
            // and no detector calls it a leak. Build one in a function that
            // returns something else and the frame goes away with the only
            // pointer to it, which is when the same missing release starts
            // being reported.
            Type::Named(name) if name == "HttpRouter" => {
                let free = self.declare_libc_fn("tyrus_http_router_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "http.router.drop")
                    .unwrap();
                return;
            }
            Type::Named(name) if name == "DigestStream" => {
                let free = self.declare_libc_fn(
                    "tyrus_crypto_digest_stream_free",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(free, &[value.into()], "digest.stream.drop")
                    .unwrap();
                return;
            }
            Type::Named(name) if name == "ChildProcess" => {
                let free =
                    self.declare_libc_fn("tyrus_child_process_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "process.child.drop")
                    .unwrap();
                return;
            }
            // A `Map` and a `Set` each own a native hash table behind a handle,
            // so the runtime releases them rather than `free` on the handle.
            Type::Map(_, _) => {
                let free = self.declare_libc_fn("tyrus_map_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "map.drop")
                    .unwrap();
                return;
            }
            Type::Set(_) => {
                let free = self.declare_libc_fn("tyrus_set_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "set.drop")
                    .unwrap();
                return;
            }
            Type::BinaryHeap(_) => {
                let free = self.declare_libc_fn("tyrus_binary_heap_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "binary_heap.drop")
                    .unwrap();
                return;
            }
            Type::BinomialHeap(_) => {
                let free =
                    self.declare_libc_fn("tyrus_binomial_heap_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "binomial_heap.drop")
                    .unwrap();
                return;
            }
            Type::UnionFind(_) => {
                let free = self.declare_libc_fn("tyrus_union_find_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "union_find.drop")
                    .unwrap();
                return;
            }
            Type::Counter(_) => {
                let free = self.declare_libc_fn("tyrus_counter_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "counter.drop")
                    .unwrap();
                return;
            }
            Type::Deque(_) => {
                let free = self.declare_libc_fn("tyrus_deque_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "deque.drop")
                    .unwrap();
                return;
            }
            Type::FenwickTree => {
                let free = self.declare_libc_fn("tyrus_fenwick_tree_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "fenwick_tree.drop")
                    .unwrap();
                return;
            }
            Type::BubbleSort => {
                let free = self.declare_libc_fn("tyrus_bubble_sort_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "bubble_sort.drop")
                    .unwrap();
                return;
            }
            Type::SegmentTree => {
                let free = self.declare_libc_fn("tyrus_segment_tree_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "segment_tree.drop")
                    .unwrap();
                return;
            }
            Type::SparseTable => {
                let free = self.declare_libc_fn("tyrus_sparse_table_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "sparse_table.drop")
                    .unwrap();
                return;
            }
            Type::AvlTree(_) => {
                let free = self.declare_libc_fn("tyrus_avl_tree_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "avl_tree.drop")
                    .unwrap();
                return;
            }
            Type::RedBlackTree(_) => {
                let free =
                    self.declare_libc_fn("tyrus_red_black_tree_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "red_black_tree.drop")
                    .unwrap();
                return;
            }
            Type::SplayTree(_) => {
                let free = self.declare_libc_fn("tyrus_splay_tree_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "splay_tree.drop")
                    .unwrap();
                return;
            }
            Type::Treap(_) => {
                let free = self.declare_libc_fn("tyrus_treap_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "treap.drop")
                    .unwrap();
                return;
            }
            Type::SortedSet(_) => {
                let free = self.declare_libc_fn("tyrus_sorted_set_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "sorted_set.drop")
                    .unwrap();
                return;
            }
            Type::SkipList(_) => {
                let free = self.declare_libc_fn("tyrus_skip_list_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "skip_list.drop")
                    .unwrap();
                return;
            }
            Type::SortedMap(_, _) => {
                let free = self.declare_libc_fn("tyrus_sorted_map_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "sorted_map.drop")
                    .unwrap();
                return;
            }
            Type::Graph(_, _) => {
                let free = self.declare_libc_fn("tyrus_graph_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "graph.drop")
                    .unwrap();
                return;
            }
            Type::SegmentTreeLazy => {
                let free =
                    self.declare_libc_fn("tyrus_segment_tree_lazy_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "segment_tree_lazy.drop")
                    .unwrap();
                return;
            }
            Type::BitSet => {
                let free = self.declare_libc_fn("tyrus_bit_set_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "bitset.drop")
                    .unwrap();
                return;
            }
            Type::LinkedList(_) => {
                let free = self.declare_libc_fn("tyrus_linked_list_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "linked_list.drop")
                    .unwrap();
                return;
            }
            Type::DoubleLinkedList(_) => {
                let free =
                    self.declare_libc_fn("tyrus_double_linked_list_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "double_linked_list.drop")
                    .unwrap();
                return;
            }
            Type::Trie => {
                let free = self.declare_libc_fn("tyrus_trie_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "trie.drop")
                    .unwrap();
                return;
            }
            Type::SuffixTree => {
                let free = self.declare_libc_fn("tyrus_suffix_tree_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "suffix_tree.drop")
                    .unwrap();
                return;
            }
            Type::Lca => {
                let free = self.declare_libc_fn("tyrus_lca_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "lca.drop")
                    .unwrap();
                return;
            }
            Type::Hld => {
                let free = self.declare_libc_fn("tyrus_hld_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "hld.drop")
                    .unwrap();
                return;
            }
            Type::Centroid => {
                let free = self.declare_libc_fn("tyrus_centroid_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "centroid.drop")
                    .unwrap();
                return;
            }
            Type::BloomFilter => {
                let free = self.declare_libc_fn("tyrus_bloom_filter_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into()], "bloom_filter.drop")
                    .unwrap();
                return;
            }
            _ => return,
        };
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[allocation.into()], "")
            .unwrap();
    }

    fn emit_owned_native_cleanups_in_scope(&mut self, scope_index: usize, exclude: Option<&str>) {
        let names = self.owned_native_vars[scope_index]
            .iter()
            .filter(|(name, _)| exclude != Some(name.as_str()))
            .map(|(name, plan)| (name.clone(), plan.clone()))
            .collect::<Vec<_>>();
        for (name, plan) in names {
            let Some((slot, ty)) = self.vars[scope_index].get(&name).cloned() else {
                continue;
            };
            if plan != ReleasePlan::Deep {
                // Deliberately not the drop glue: it walks the *type*, and
                // every plan other than `Deep` exists precisely because the
                // type over-describes what was allocated.
                let value = self
                    .builder
                    .build_load(self.llvm_type(&ty), slot, "native.cleanup")
                    .unwrap();
                self.emit_owned_native_release(value, &ty, &plan);
                continue;
            }
            if self.async_owned_value_supported(&ty) {
                if let Some(function) = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                {
                    self.emit_async_drop_value_in_place(function, slot, &ty)
                        .expect("internal: supported native owned value has no drop glue");
                    continue;
                }
            }
            let value = self
                .builder
                .build_load(self.llvm_type(&ty), slot, "native.cleanup")
                .unwrap();
            self.emit_owned_native_value_free(value, &ty);
        }
    }

    fn emit_owned_native_cleanups_for_names(&mut self, scope_index: usize, names: &[String]) {
        for name in names {
            let Some(plan) = self.owned_native_vars[scope_index].get(name).cloned() else {
                continue;
            };
            let Some((slot, ty)) = self.vars[scope_index].get(name).cloned() else {
                continue;
            };
            let value = self
                .builder
                .build_load(self.llvm_type(&ty), slot, "repl.cleanup")
                .unwrap();
            self.emit_owned_native_release(value, &ty, &plan);
        }
    }

    /// The `Type::Map`/`Type::Set` sibling of `emit_owned_native_cleanups_in_
    /// scope`, for a binding whose ownership was not decided at compile time.
    /// The bit was loaded from `tyrus.return.owned` right after the call that
    /// produced it — see `record_conditionally_owned_result` — and is branched
    /// on here, at release, rather than at registration: whether to free is a
    /// fact about *which return statement ran in the callee*, unknowable until
    /// the callee has actually run.
    fn emit_conditionally_owned_cleanups_in_scope(
        &mut self,
        scope_index: usize,
        exclude: Option<&str>,
    ) {
        let names = self.conditionally_owned_vars[scope_index]
            .iter()
            .filter(|(name, _)| exclude != Some(name.as_str()))
            .map(|(name, bit)| (name.clone(), *bit))
            .collect::<Vec<_>>();
        for (name, bit) in names {
            let Some((slot, ty)) = self.vars[scope_index].get(&name).cloned() else {
                continue;
            };
            let Some(function) = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
            else {
                continue;
            };
            let value = self
                .builder
                .build_load(self.llvm_type(&ty), slot, "conditional.owned.cleanup")
                .unwrap();
            self.emit_conditionally_owned_release(value, &ty, bit, function);
        }
    }

    /// The `mutable_string_ownership` sibling of `emit_owned_native_cleanups_
    /// in_scope`/`emit_conditionally_owned_cleanups_in_scope`: releases a
    /// mutable `string` local's current value if its runtime ownership bit
    /// says it is owned, at scope exit.
    fn emit_mutable_string_ownership_cleanups_in_scope(
        &mut self,
        scope_index: usize,
        exclude: Option<&str>,
    ) {
        let names = self.mutable_string_ownership[scope_index]
            .iter()
            .filter(|(name, _)| exclude != Some(name.as_str()))
            .map(|(name, bit_slot)| (name.clone(), *bit_slot))
            .collect::<Vec<_>>();
        for (name, bit_slot) in names {
            let Some((slot, _ty)) = self.vars[scope_index].get(&name).cloned() else {
                continue;
            };
            let Some(function) = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
            else {
                continue;
            };
            self.emit_mutable_string_release_if_owned(function, &name, slot, bit_slot);
        }
    }

    /// Frees the string currently in `slot` if `bit_slot`'s runtime bit says
    /// it is owned — the release half of the mutable-string-ownership bit
    /// mechanism, shared between scope exit and reassignment.
    fn emit_mutable_string_release_if_owned(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        bit_slot: PointerValue<'ctx>,
    ) {
        let owned = self
            .builder
            .build_load(
                self.context.bool_type(),
                bit_slot,
                &format!("mut.str.{name}.owned"),
            )
            .unwrap()
            .into_int_value();
        let release = self
            .context
            .append_basic_block(function, "release.mutable.string");
        let next = self
            .context
            .append_basic_block(function, "release.mutable.string.next");
        self.builder
            .build_conditional_branch(owned, release, next)
            .unwrap();
        self.builder.position_at_end(release);
        // Loads the whole string rather than its pointer. The side-channel bit
        // above says *whether* this binding owns what it holds; only the value
        // knows how to give it up, since the allocation starts before the text
        // and how many references remain is recorded there.
        let value = self
            .builder
            .build_load(
                self.string_abi_type(),
                slot,
                &format!("mut.str.{name}.value"),
            )
            .unwrap()
            .into_struct_value();
        self.emit_string_release(value)
            .expect("releasing a rebound string is always emittable");
        self.builder.build_unconditional_branch(next).unwrap();
        self.builder.position_at_end(next);
    }

    /// The stack slot holding a mutable `string` local's runtime ownership
    /// bit, if `name` is tracked this way — searched innermost scope first,
    /// like `load_var`.
    pub(super) fn mutable_string_ownership_slot(&self, name: &str) -> Option<PointerValue<'ctx>> {
        self.mutable_string_ownership
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }

    pub(super) fn register_mutable_string_ownership(
        &mut self,
        name: &str,
        bit_slot: PointerValue<'ctx>,
    ) {
        if let Some(scope) = self.mutable_string_ownership.last_mut() {
            scope.insert(name.to_string(), bit_slot);
        }
    }

    /// Reassigns a mutable `string` local tracked by
    /// `mutable_string_ownership`: releases the current value if the bit
    /// says it is owned, stores the new value, and rewrites the bit for it.
    pub(super) fn replace_mutable_string_ownership(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        bit_slot: PointerValue<'ctx>,
        value: StructValue<'ctx>,
        new_owned: bool,
    ) {
        self.emit_mutable_string_release_if_owned(function, name, slot, bit_slot);
        self.builder.build_store(slot, value).unwrap();
        self.builder
            .build_store(
                bit_slot,
                self.context.bool_type().const_int(new_owned as u64, false),
            )
            .unwrap();
    }

    pub(super) fn replace_mutable_string_ownership_with_bit(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        bit_slot: PointerValue<'ctx>,
        value: StructValue<'ctx>,
        new_owned: IntValue<'ctx>,
    ) {
        self.emit_mutable_string_release_if_owned(function, name, slot, bit_slot);
        self.builder.build_store(slot, value).unwrap();
        self.builder.build_store(bit_slot, new_owned).unwrap();
    }

    /// The `string_array_ownership` sibling of
    /// `emit_mutable_string_ownership_cleanups_in_scope`: releases a tracked
    /// `string[]` local under whatever mode its slot holds at scope exit.
    fn emit_string_array_ownership_cleanups_in_scope(
        &mut self,
        scope_index: usize,
        exclude: Option<&str>,
    ) {
        let names = self.string_array_ownership[scope_index]
            .iter()
            .filter(|(name, _)| exclude != Some(name.as_str()))
            .map(|(name, mode_slot)| (name.clone(), *mode_slot))
            .collect::<Vec<_>>();
        for (name, mode_slot) in names {
            // Indexed rather than unwrapped: the mode stack and `vars` are
            // pushed and popped together, but a body emitted with a `vars`
            // stack of its own (a closure, an HTTP handler) has to swap this
            // stack too, and a missed swap should not take the compiler down.
            let Some((slot, ty)) = self
                .vars
                .get(scope_index)
                .and_then(|scope| scope.get(&name))
                .cloned()
            else {
                continue;
            };
            let Some(function) = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
            else {
                continue;
            };
            self.emit_string_array_release_by_mode(function, &name, slot, mode_slot, &ty);
        }
    }

    /// Releases the `string[]` currently in `slot` under `mode_slot`'s runtime
    /// mode: `2` frees the elements and the buffer, anything else frees the
    /// buffer alone. Shared between scope exit and reassignment.
    ///
    /// Reading the mode rather than assuming one is the whole point of the
    /// mechanism: mode `1` holds `.rodata` pointers that must never reach
    /// `free`, and only the run that actually mutated the array knows it was
    /// promoted to `2`.
    pub(super) fn emit_string_array_release_by_mode(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        mode_slot: PointerValue<'ctx>,
        ty: &Type,
    ) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let mode = self
            .builder
            .build_load(
                self.context.i8_type(),
                mode_slot,
                &format!("str.array.{name}.mode"),
            )
            .unwrap()
            .into_int_value();
        let deep = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                mode,
                self.context.i8_type().const_int(2, false),
                &format!("str.array.{name}.deep"),
            )
            .unwrap();
        let release_deep = self
            .context
            .append_basic_block(function, "release.string.array.deep");
        let check_buffer = self
            .context
            .append_basic_block(function, "check.string.array.buffer");
        let release_buffer = self
            .context
            .append_basic_block(function, "release.string.array.buffer");
        let next = self
            .context
            .append_basic_block(function, "release.string.array.next");
        self.builder
            .build_conditional_branch(deep, release_deep, check_buffer)
            .unwrap();
        // Mode `0` releases nothing: the binding is holding an array it does
        // not own, which is what a reassignment from another binding leaves
        // behind. Releasing the buffer there would free it out from under
        // whoever does own it.
        self.builder.position_at_end(check_buffer);
        let shallow = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                mode,
                self.context.i8_type().const_int(1, false),
                &format!("str.array.{name}.shallow"),
            )
            .unwrap();
        self.builder
            .build_conditional_branch(shallow, release_buffer, next)
            .unwrap();

        self.builder.position_at_end(release_deep);
        let drop_contents =
            self.declare_libc_fn("tyrus_array_drop_string_contents", &[pointer.into()], None);
        self.builder
            .build_call(drop_contents, &[slot.into()], "")
            .unwrap();
        self.builder.build_unconditional_branch(next).unwrap();

        self.builder.position_at_end(release_buffer);
        let array_type = self.llvm_type(ty);
        let array = self
            .builder
            .build_load(array_type, slot, &format!("str.array.{name}.value"))
            .unwrap()
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, &format!("str.array.{name}.data"))
            .unwrap()
            .into_pointer_value();
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder.build_call(free, &[data.into()], "").unwrap();
        self.builder.build_unconditional_branch(next).unwrap();
        self.builder.position_at_end(next);
    }

    /// Promotes a tracked `string[]` local to mode `2` before it is mutated,
    /// cloning the elements it still borrows so the array owns every one of
    /// them afterwards. The synchronous mirror of
    /// `normalize_async_string_array_for_mutation`.
    ///
    /// The clone happens only on the mode-`1` path, so a static array that is
    /// never mutated never allocates, and one that is mutated pays for the
    /// promotion exactly once — every later mutation reads mode `2` and skips
    /// straight through. Promoting before the mutation is what makes `fill`,
    /// `splice` and `copyWithin` safe to run in their owned-string forms: those
    /// free whatever element they overwrite, which is only ever correct once
    /// nothing in the array is a `.rodata` pointer.
    pub(super) fn normalize_string_array_for_mutation(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        mode_slot: PointerValue<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let mode = self
            .builder
            .build_load(
                self.context.i8_type(),
                mode_slot,
                &format!("str.array.{name}.mutation.mode"),
            )
            .unwrap()
            .into_int_value();
        let shallow = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                mode,
                self.context.i8_type().const_int(1, false),
                &format!("str.array.{name}.mutation.shallow"),
            )
            .unwrap();
        let normalize = self
            .context
            .append_basic_block(function, "normalize.string.array.for.mutation");
        let ready = self
            .context
            .append_basic_block(function, "mutate.string.array");
        self.builder
            .build_conditional_branch(shallow, normalize, ready)
            .unwrap();

        self.builder.position_at_end(normalize);
        let array_type = self.llvm_type(ty);
        let cloned = self
            .builder
            .build_alloca(array_type, &format!("{name}.array.mutation.clone"))
            .unwrap();
        let clone = self.declare_libc_fn(
            "tyrus_array_clone_strings",
            &[pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let status = self
            .builder
            .build_call(
                clone,
                &[slot.into(), cloned.into()],
                &format!("{name}.array.mutation.clone.status"),
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_abort_if_negative(status, "string-array mutation", "string.array")?;
        // The elements were never this binding's to free at mode `1`; only the
        // buffer holding them was, and the clone replaces it.
        let previous = self
            .builder
            .build_load(array_type, slot, &format!("{name}.array.mutation.previous"))
            .unwrap()
            .into_struct_value();
        let previous_data = self
            .builder
            .build_extract_value(previous, 0, &format!("{name}.array.mutation.previous.data"))
            .unwrap()
            .into_pointer_value();
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[previous_data.into()], "")
            .unwrap();
        let cloned_value = self
            .builder
            .build_load(array_type, cloned, &format!("{name}.array.mutation.cloned"))
            .unwrap();
        self.builder.build_store(slot, cloned_value).unwrap();
        self.builder
            .build_store(mode_slot, self.context.i8_type().const_int(2, false))
            .unwrap();
        self.builder.build_unconditional_branch(ready).unwrap();
        self.builder.position_at_end(ready);
        Ok(())
    }

    /// The stack slot holding a `string[]` local's runtime ownership mode, if
    /// `name` is tracked this way — searched innermost scope first, like
    /// `load_var`.
    pub(super) fn string_array_ownership_slot(&self, name: &str) -> Option<PointerValue<'ctx>> {
        self.string_array_ownership
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }

    pub(super) fn register_string_array_ownership(
        &mut self,
        name: &str,
        mode_slot: PointerValue<'ctx>,
    ) {
        if let Some(scope) = self.string_array_ownership.last_mut() {
            scope.insert(name.to_string(), mode_slot);
        }
    }

    /// The mode a value being bound to a tracked `string[]` should carry:
    /// `2` when it owns its elements, `1` when it owns only its buffer, and
    /// `0` when it owns nothing and the binding must release nothing. Consumes
    /// the pending registration, since the binding takes the value over.
    pub(super) fn take_string_array_binding_mode(&mut self, value: BasicValueEnum<'ctx>) -> u64 {
        let Some(index) = self
            .pending_owned_native_results
            .iter()
            .position(|(pending, _, _)| pending.as_value_ref() == value.as_value_ref())
        else {
            return 0;
        };
        match &self.pending_owned_native_results[index].2 {
            ReleasePlan::Buffer => {
                self.pending_owned_native_results.remove(index);
                1
            }
            ReleasePlan::Deep => {
                self.pending_owned_native_results.remove(index);
                2
            }
            // A plan this mode cannot describe — a mixed literal's
            // `ArrayElements`, say — is left registered so the value keeps
            // being released the way it already was, and the binding claims
            // nothing.
            _ => 0,
        }
    }

    /// Reassigns a tracked `string[]` local: releases the array currently in
    /// `slot` under its mode, stores the new one, and rewrites the mode for it.
    /// The array sibling of `replace_mutable_string_ownership`.
    pub(super) fn replace_string_array_ownership(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        mode_slot: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) {
        let new_mode = self.take_string_array_binding_mode(value);
        self.emit_string_array_release_by_mode(function, name, slot, mode_slot, ty);
        self.builder.build_store(slot, value).unwrap();
        self.builder
            .build_store(mode_slot, self.context.i8_type().const_int(new_mode, false))
            .unwrap();
    }

    pub(super) fn record_owned_native_result(&mut self, value: BasicValueEnum<'ctx>, ty: Type) {
        self.record_owned_native_result_with(value, ty, ReleasePlan::Deep);
    }

    pub(super) fn record_owned_native_result_with(
        &mut self,
        value: BasicValueEnum<'ctx>,
        ty: Type,
        plan: ReleasePlan,
    ) {
        if (!self.async_results.is_empty() && self.async_temporaries_tracked == 0)
            || self.optional_chain_depth > 0
        {
            return;
        }
        self.pending_owned_native_results.push((value, ty, plan));
    }

    /// Takes a pending result out, returning how it was to be released.
    ///
    /// [`Self::forget_owned_native_result`] answers *whether* a value was
    /// owned, which is all an aggregate claiming itself wholesale needs. An
    /// aggregate releasing its parts individually needs the plan itself, so it
    /// can hand each part the release it was recorded with.
    pub(super) fn take_owned_native_result(
        &mut self,
        value: BasicValueEnum<'ctx>,
    ) -> Option<ReleasePlan> {
        let index = self
            .pending_owned_native_results
            .iter()
            .position(|(pending, _, _)| pending.as_value_ref() == value.as_value_ref())?;
        let (_, _, plan) = self.pending_owned_native_results.remove(index);
        Some(plan)
    }

    /// Like [`Self::take_owned_native_result`], but also returns the type —
    /// needed by a caller (a ternary's merge point) that re-records ownership
    /// against a different value (a phi) than the one that was recorded.
    pub(super) fn take_owned_native_result_with_type(
        &mut self,
        value: BasicValueEnum<'ctx>,
    ) -> Option<(Type, ReleasePlan)> {
        let index = self
            .pending_owned_native_results
            .iter()
            .position(|(pending, _, _)| pending.as_value_ref() == value.as_value_ref())?;
        let (_, ty, plan) = self.pending_owned_native_results.remove(index);
        Some((ty, plan))
    }

    pub(super) fn forget_owned_native_result(&mut self, value: BasicValueEnum<'ctx>) -> bool {
        if let Some(index) = self
            .pending_owned_native_results
            .iter()
            .position(|(pending, _, _)| pending.as_value_ref() == value.as_value_ref())
        {
            self.pending_owned_native_results.remove(index);
            true
        } else {
            false
        }
    }

    pub(super) fn transfer_owned_native_result(&mut self, name: &str, value: BasicValueEnum<'ctx>) {
        let Some(index) = self
            .pending_owned_native_results
            .iter()
            .position(|(pending, _, _)| pending.as_value_ref() == value.as_value_ref())
        else {
            return;
        };
        // The entry leaves the pending list either way: this value now belongs
        // to a binding, and the statement-end sweep must not free it. Only
        // where it goes differs. Synchronously it becomes an `owned_native_vars`
        // entry, so scope exit releases it — the plan travels with the binding,
        // since scope cleanup looks the value up by name and reads its declared
        // type, which cannot say whether the parts were allocated. Inside an
        // async function the heap frame's own drop glue already owns the slot,
        // so the registration is simply dropped.
        //
        // Leaving it pending in the async case was a use-after-free waiting for
        // `async_temporaries_tracked` to start recording anything at all: the
        // frame freed the array at scope exit and the sweep freed it again at
        // the end of the very statement that declared it.
        let (_, _, plan) = self.pending_owned_native_results.remove(index);
        if self.async_results.is_empty() {
            if let Some(scope) = self.owned_native_vars.last_mut() {
                scope.insert(name.to_string(), plan);
            }
        }
    }

    /// A call result from a function in `fn_conditionally_owned_returns`,
    /// awaiting transfer or end-of-expression cleanup — the runtime-bit
    /// sibling of `record_owned_native_result_with`. `bit` is the value
    /// already loaded from `tyrus.return.owned` right after the call, so it
    /// dominates the same way that call's own result does.
    pub(super) fn record_conditionally_owned_result(
        &mut self,
        value: BasicValueEnum<'ctx>,
        ty: Type,
        bit: IntValue<'ctx>,
    ) {
        if !self.async_results.is_empty() || self.optional_chain_depth > 0 {
            return;
        }
        self.pending_conditionally_owned_results
            .push((value, ty, bit));
    }

    /// The runtime-bit sibling of `transfer_owned_native_result`: moves a
    /// pending conditional result to the binding that names it, so scope exit
    /// releases it under the same bit it was recorded with.
    pub(super) fn transfer_conditionally_owned_result(
        &mut self,
        name: &str,
        value: BasicValueEnum<'ctx>,
    ) {
        let Some(index) = self
            .pending_conditionally_owned_results
            .iter()
            .position(|(pending, _, _)| pending.as_value_ref() == value.as_value_ref())
        else {
            return;
        };
        // Mirrors `transfer_owned_native_result`: the pending entry goes in
        // both cases, and only an async frame keeps the release to itself.
        let (_, _, bit) = self.pending_conditionally_owned_results.remove(index);
        if self.async_results.is_empty() {
            if let Some(scope) = self.conditionally_owned_vars.last_mut() {
                scope.insert(name.to_string(), bit);
            }
        }
    }

    /// Releases a conditionally-owned value directly, guarded by its bit —
    /// the runtime-bit sibling of `emit_owned_native_release`'s `Deep` arm.
    /// Used both for an unbound temporary (`discard_owned_native_result`) and,
    /// loaded from a binding's slot, at scope exit.
    fn emit_conditionally_owned_release(
        &mut self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        bit: IntValue<'ctx>,
        function: FunctionValue<'ctx>,
    ) {
        let release = self
            .context
            .append_basic_block(function, "conditional.owned.release");
        let done = self
            .context
            .append_basic_block(function, "conditional.owned.done");
        self.builder
            .build_conditional_branch(bit, release, done)
            .unwrap();
        self.builder.position_at_end(release);
        self.emit_owned_native_value_free(value, ty);
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(done);
    }

    pub(super) fn has_nested_owned_native_results(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> bool {
        self.async_results.is_empty()
            && self.async_owned_value_supported(ty)
            && self
                .pending_owned_native_results
                .iter()
                .any(|(pending, _, _)| pending.as_value_ref() != value.as_value_ref())
    }

    pub(super) fn mark_owned_synchronous_value(&mut self, name: &str) {
        self.mark_owned_synchronous_value_with(name, ReleasePlan::Deep);
    }

    pub(super) fn mark_owned_synchronous_value_with(&mut self, name: &str, plan: ReleasePlan) {
        if self.async_results.is_empty() {
            if let Some(scope) = self.owned_native_vars.last_mut() {
                scope.insert(name.to_string(), plan);
            }
        }
    }

    /// Promotes an already-declared synchronous binding after a mutation puts
    /// an owned value inside it. Unlike declaration-time ownership, the
    /// mutation may be emitted from a nested lexical scope, so the release
    /// plan must be attached to the scope that actually stores the binding.
    pub(super) fn promote_owned_synchronous_binding(&mut self, name: &str) {
        if !self.async_results.is_empty() {
            return;
        }
        let Some(scope_index) = (0..self.vars.len())
            .rev()
            .find(|index| self.vars[*index].contains_key(name))
        else {
            return;
        };
        self.owned_native_vars[scope_index].insert(name.to_string(), ReleasePlan::Deep);
    }

    /// Hands the release of `source` over to `name`, for a move that copied a
    /// header and shared the buffer underneath it.
    ///
    /// Only one of the two names may release that buffer, and after a move the
    /// checker rejects every later use of `source` (`E0382`), so the survivor
    /// has to be the destination — the source's pointer can go stale the moment
    /// the destination reallocates.
    ///
    /// Silent when `source` owns nothing: a borrowed parameter and a `Copy`
    /// binding both reach here and neither has a release to give away.
    pub(super) fn transfer_owned_binding(&mut self, source: &str, name: &str) {
        if !self.async_results.is_empty() {
            return;
        }
        let Some(scope_index) = (0..self.vars.len())
            .rev()
            .find(|index| self.vars[*index].contains_key(source))
        else {
            return;
        };
        // A binding's release lives in exactly one of four registries,
        // depending on how its ownership is described: a static plan, a runtime
        // mode byte for a `string[]`, a runtime bit for a `string`, or a
        // conditional bit from a call. Whichever holds `source`, the entry moves
        // to `name` unchanged — for the two runtime forms that means sharing the
        // very slot the source read, since the slot is what answers "release
        // what?" and the answer does not change by being renamed.
        if let Some(plan) = self.owned_native_vars[scope_index].remove(source) {
            if let Some(scope) = self.owned_native_vars.last_mut() {
                scope.insert(name.to_string(), plan);
            }
        }
        if let Some(mode_slot) = self.string_array_ownership[scope_index].remove(source) {
            if let Some(scope) = self.string_array_ownership.last_mut() {
                scope.insert(name.to_string(), mode_slot);
            }
        }
        if let Some(bit_slot) = self.mutable_string_ownership[scope_index].remove(source) {
            if let Some(scope) = self.mutable_string_ownership.last_mut() {
                scope.insert(name.to_string(), bit_slot);
            }
        }
        if let Some(bit) = self.conditionally_owned_vars[scope_index].remove(source) {
            if let Some(scope) = self.conditionally_owned_vars.last_mut() {
                scope.insert(name.to_string(), bit);
            }
        }
    }

    pub(super) fn dispose_owned_native_binding(&mut self, name: &str) {
        let Some(scope_index) = (0..self.vars.len())
            .rev()
            .find(|index| self.vars[*index].contains_key(name))
        else {
            return;
        };
        self.owned_native_vars[scope_index].remove(name);
        self.string_array_ownership[scope_index].remove(name);
        self.mutable_string_ownership[scope_index].remove(name);
        self.conditionally_owned_vars[scope_index].remove(name);
        let Some((slot, ty)) = self.vars[scope_index].get(name).cloned() else {
            return;
        };
        if matches!(transparent_codegen_type(&ty), Type::Named(ref value) if value == "DigestStream")
        {
            let null = self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .const_null();
            self.builder.build_store(slot, null).unwrap();
        }
    }

    pub(super) fn prepare_owned_native_assignment(
        &mut self,
        name: &str,
        slot: PointerValue<'ctx>,
        ty: &Type,
        value: BasicValueEnum<'ctx>,
    ) {
        if !self.async_results.is_empty() {
            return;
        }
        // A mutable `string` local reassigned through a loop is tracked by
        // its own runtime ownership bit instead (`mutable_string_ownership`)
        // — a static plan here cannot see what a *previous runtime
        // iteration* of the same `Assign` produced, only what compiling it
        // once could prove, so entering it here too would either miss the
        // release the bit already handles or, worse, claim the same pointer
        // twice.
        if self.mutable_string_ownership_slot(name).is_some() {
            return;
        }
        let owns_new_value = self
            .pending_owned_native_results
            .iter()
            .position(|(pending, _, _)| pending.as_value_ref() == value.as_value_ref());
        let Some(pending_index) = owns_new_value else {
            return;
        };
        let scope_index = (0..self.vars.len())
            .rev()
            .find(|index| self.vars[*index].contains_key(name));
        let Some(scope_index) = scope_index else {
            return;
        };
        // The binding is about to point somewhere else, so what it owned now
        // has to go — under the plan it was taken with, not the new one.
        if let Some(previous_plan) = self.owned_native_vars[scope_index].get(name).cloned() {
            let previous = self
                .builder
                .build_load(self.llvm_type(ty), slot, "native.replace.previous")
                .unwrap();
            self.emit_owned_native_release(previous, ty, &previous_plan);
        }
        let (_, _, plan) = self.pending_owned_native_results.remove(pending_index);
        self.owned_native_vars[scope_index].insert(name.to_string(), plan);
    }

    /// The release plan `name`'s own binding was registered with, if it was
    /// claimed as owned at all. `Deep`/`Fields` mean its elements were
    /// individually proven to be allocations at construction (e.g. a
    /// `string[]` literal with at least one computed element); `Buffer`
    /// means only the array's own buffer is owned and its elements are
    /// static — freeing one would be the same class of bug
    /// `range-slicing-owned-strings` closed for `.slice()`.
    pub(super) fn owned_native_plan_for(&self, name: &str) -> Option<ReleasePlan> {
        let scope_index = (0..self.vars.len())
            .rev()
            .find(|index| self.vars[*index].contains_key(name))?;
        self.owned_native_vars[scope_index].get(name).cloned()
    }

    /// The runtime-bit sibling of `prepare_owned_native_assignment`: releases
    /// whatever the binding used to hold under its old bit before the slot is
    /// overwritten, and claims the new pending result so it is not later
    /// swept as an abandoned temporary.
    pub(super) fn prepare_conditionally_owned_assignment(
        &mut self,
        name: &str,
        slot: PointerValue<'ctx>,
        ty: &Type,
        value: BasicValueEnum<'ctx>,
    ) {
        if !self.async_results.is_empty() {
            return;
        }
        let owns_new_value = self
            .pending_conditionally_owned_results
            .iter()
            .position(|(pending, _, _)| pending.as_value_ref() == value.as_value_ref());
        let Some(pending_index) = owns_new_value else {
            return;
        };
        let scope_index = (0..self.vars.len())
            .rev()
            .find(|index| self.vars[*index].contains_key(name));
        let Some(scope_index) = scope_index else {
            return;
        };
        if let Some(previous_bit) = self.conditionally_owned_vars[scope_index]
            .get(name)
            .copied()
        {
            if let Some(function) = self.builder.get_insert_block().and_then(|b| b.get_parent()) {
                let previous = self
                    .builder
                    .build_load(self.llvm_type(ty), slot, "conditional.replace.previous")
                    .unwrap();
                self.emit_conditionally_owned_release(previous, ty, previous_bit, function);
            }
        }
        let (_, _, bit) = self
            .pending_conditionally_owned_results
            .remove(pending_index);
        self.conditionally_owned_vars[scope_index].insert(name.to_string(), bit);
    }

    pub(super) fn discard_owned_native_result(&mut self) {
        // A `for...of` iterating an owned native result pushes a guard marking
        // its pending entries as untouchable by the loop body's own expression
        // statements; those entries are released once, by the loop's exit
        // block. Without the guard the very first expression-statement in the
        // body would drain the whole list, freeing the iterable's array mid
        // loop. `pending_owned_native_guard` is empty outside a loop, so
        // `split_off(0)` keeps the ordinary "drain everything" behaviour.
        let guard = self
            .pending_owned_native_guard
            .last()
            .map(|(_, guard)| *guard)
            .unwrap_or(0);
        // The guard records a length of the owned list. The conditional list is
        // parallel but independent, so its entries can be fewer than `guard`;
        // clamp, or `split_off` would panic on an empty list. Guarded entries
        // are simply kept: the loop's exit block releases them with the rest.
        let guard = guard.min(self.pending_owned_native_results.len());
        let pending = self.pending_owned_native_results.split_off(guard);
        for (value, ty, plan) in pending {
            self.emit_owned_native_release(value, &ty, &plan);
        }
        // A conditionally-owned result used as a temporary — never bound to a
        // name, so never reaching `transfer_conditionally_owned_result` — is
        // discarded here the same way: released under its own runtime bit,
        // never unconditionally.
        let conditional_guard = guard.min(self.pending_conditionally_owned_results.len());
        let conditional = self
            .pending_conditionally_owned_results
            .split_off(conditional_guard);
        for (value, ty, bit) in conditional {
            let Some(function) = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
            else {
                continue;
            };
            self.emit_conditionally_owned_release(value, &ty, bit, function);
        }
    }

    /// Releases the iterable array of every `for...of` the current statement
    /// is nested inside, without consuming the bookkeeping.
    ///
    /// Emitted on each `return` inside such a loop: that path never reaches
    /// the loop's exit block, where the release otherwise lives. The entries
    /// survive the call because every other `return`, and the exit block
    /// itself, is a separate block that needs its own release — releasing the
    /// same value in two blocks neither of which reaches the other is one
    /// release at run time.
    pub(super) fn emit_for_of_iterable_cleanups(&mut self) {
        for (value, ty, plan) in self.for_of_iterable_cleanups.clone().into_iter().rev() {
            self.emit_owned_native_release(value, &ty, &plan);
        }
    }

    pub(super) fn discard_all_owned_native_results(&mut self) {
        let pending = std::mem::take(&mut self.pending_owned_native_results);
        for (value, ty, plan) in pending {
            self.emit_owned_native_release(value, &ty, &plan);
        }
        let conditional = std::mem::take(&mut self.pending_conditionally_owned_results);
        for (value, ty, bit) in conditional {
            let Some(function) = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
            else {
                continue;
            };
            self.emit_conditionally_owned_release(value, &ty, bit, function);
        }
    }

    /// Emits the cleanup for the currently pending temporary results without
    /// consuming their bookkeeping. This is for generated failure branches:
    /// the branch leaves the expression at runtime, while the compiler must
    /// retain the same records to emit the ordinary cleanup on the success
    /// branch.
    pub(super) fn emit_pending_owned_native_result_cleanup(&mut self) {
        for (value, ty, plan) in self.pending_owned_native_results.clone() {
            self.emit_owned_native_release(value, &ty, &plan);
        }
        let Some(function) = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
        else {
            return;
        };
        for (value, ty, bit) in self.pending_conditionally_owned_results.clone() {
            self.emit_conditionally_owned_release(value, &ty, bit, function);
        }
    }

    pub(super) fn transfer_owned_native_return(&mut self, value: BasicValueEnum<'ctx>) {
        if let Some(index) = self
            .pending_owned_native_results
            .iter()
            .position(|(pending, _, _)| pending.as_value_ref() == value.as_value_ref())
        {
            self.pending_owned_native_results.remove(index);
        }
        self.discard_all_owned_native_results();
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

    fn bind_async_frame_locals(&mut self) {
        let slots = self
            .async_frame_slots
            .last()
            .into_iter()
            .flat_map(|slots| slots.iter())
            .map(|(name, (slot, ty))| (name.clone(), *slot, ty.clone()))
            .collect::<Vec<_>>();
        for (name, slot, ty) in slots {
            self.store_var(&name, slot, ty);
        }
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
        &mut self,
        name: &str,
    ) -> Option<PointerValue<'ctx>> {
        self.async_frame_string_array_ownership
            .last()
            .and_then(|slots| slots.get(name))
            .copied()
    }

    pub(super) fn async_frame_owns_value(&self, name: &str) -> bool {
        self.async_frame_owned_values
            .last()
            .is_some_and(|values| values.contains(name))
    }

    pub(super) fn mark_async_frame_value_initialized(&mut self, name: &str, initialized: bool) {
        let Some(slot) = self
            .async_frame_owned_initialization
            .last()
            .and_then(|slots| slots.get(name))
            .copied()
        else {
            return;
        };
        self.builder
            .build_store(
                slot,
                self.context
                    .bool_type()
                    .const_int(u64::from(initialized), false),
            )
            .unwrap();
    }

    fn mark_async_frame_slot_uninitialized(&mut self, slot: PointerValue<'ctx>) {
        self.mark_async_frame_slot_initialized(slot, false);
    }

    fn mark_async_frame_slot_initialized(&mut self, slot: PointerValue<'ctx>, initialized: bool) {
        let name = self.async_frame_slots.last().and_then(|slots| {
            slots
                .iter()
                .find(|(_, (candidate, _))| candidate.as_value_ref() == slot.as_value_ref())
                .map(|(name, _)| name.clone())
        });
        if let Some(name) = name {
            self.mark_async_frame_value_initialized(&name, initialized);
        }
    }

    pub(super) fn clear_async_frame_local_before_store(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let storage = if self
            .async_frame_owned_initialization
            .last()
            .is_some_and(|slots| slots.contains_key(name))
        {
            AsyncLocalStorage::OwnedValue
        } else if let Some(storage) = self
            .async_frame_local_storage
            .last()
            .and_then(|storage| storage.get(name))
            .copied()
        {
            storage
        } else {
            return Ok(());
        };
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match storage {
            AsyncLocalStorage::OwnedString => {
                let value = self
                    .builder
                    .build_load(self.string_abi_type(), slot, "async.local.previous.string")
                    .unwrap()
                    .into_struct_value();
                self.emit_string_release(value)?;
            }
            AsyncLocalStorage::CopyArray | AsyncLocalStorage::StaticStringArray => {
                let value = self
                    .builder
                    .build_load(self.llvm_type(ty), slot, "async.local.previous.array")
                    .unwrap()
                    .into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(value, 0, "async.local.previous.array.data")
                    .unwrap();
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[data.into()], "").unwrap();
            }
            AsyncLocalStorage::OwnedStringArray => {
                let drop_contents = self.declare_libc_fn(
                    "tyrus_array_drop_string_contents",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(drop_contents, &[slot.into()], "")
                    .unwrap();
            }
            AsyncLocalStorage::OwnedValue => {
                let initialized = self
                    .async_frame_owned_initialization
                    .last()
                    .and_then(|slots| slots.get(name))
                    .copied()
                    .ok_or_else(|| {
                        format!("internal: async owned local `{name}` has no initialization flag")
                    })?;
                let present = self
                    .builder
                    .build_load(
                        self.context.bool_type(),
                        initialized,
                        "async.local.initialized",
                    )
                    .unwrap()
                    .into_int_value();
                let drop = self
                    .context
                    .append_basic_block(function, "async.local.drop");
                let next = self
                    .context
                    .append_basic_block(function, "async.local.drop.next");
                self.builder
                    .build_conditional_branch(present, drop, next)
                    .unwrap();
                self.builder.position_at_end(drop);
                self.emit_async_drop_value_in_place(function, slot, ty)?;
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(next).unwrap();
                }
                self.builder.position_at_end(next);
                self.mark_async_frame_value_initialized(name, false);
            }
            AsyncLocalStorage::StaticObject => {
                if let Some(fields) = self.async_object_fields(ty) {
                    let object_type = self.llvm_type(ty).into_struct_type();
                    for (index, field) in fields.iter().enumerate() {
                        let field_type = self.resolve_type(&field_storage_type(field));
                        if !async_string_array(&field_type) {
                            continue;
                        }
                        let field_slot = self
                            .builder
                            .build_struct_gep(
                                object_type,
                                slot,
                                index as u32,
                                "async.local.previous.object.array",
                            )
                            .unwrap();
                        let array = self
                            .builder
                            .build_load(
                                self.llvm_type(&field_type),
                                field_slot,
                                "async.local.previous.object.array.value",
                            )
                            .unwrap()
                            .into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "async.local.previous.object.array.data")
                            .unwrap();
                        let free = self.declare_libc_fn("free", &[pointer.into()], None);
                        self.builder.build_call(free, &[data.into()], "").unwrap();
                    }
                }
            }
            AsyncLocalStorage::TrackedString => {
                let ownership = self.async_frame_string_ownership(name).ok_or_else(|| {
                    format!("internal: async string `{name}` has no ownership flag")
                })?;
                self.replace_async_string_local(
                    function,
                    name,
                    slot,
                    ownership,
                    self.null_string(),
                    false,
                );
            }
            AsyncLocalStorage::TrackedCopyArray => {
                let value = self.llvm_type(ty).const_zero().into_struct_value();
                self.replace_async_copy_array_local(function, name, slot, value);
            }
            AsyncLocalStorage::TrackedStringArray => {
                let ownership = self
                    .async_frame_string_array_ownership(name)
                    .ok_or_else(|| {
                        format!("internal: async string array `{name}` has no ownership mode")
                    })?;
                let value = self.llvm_type(ty).const_zero().into_struct_value();
                self.replace_async_string_array_local(function, name, slot, ownership, value, 0);
            }
            AsyncLocalStorage::None => {}
        }
        Ok(())
    }

    fn store_async_nested_await_action(
        &mut self,
        function: FunctionValue<'ctx>,
        action: &AsyncNestedAwaitAction,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let name = match action {
            AsyncNestedAwaitAction::Discard => return Ok(()),
            AsyncNestedAwaitAction::Binding { name, .. }
            | AsyncNestedAwaitAction::Assignment { name } => name,
        };
        let (slot, _) = self
            .async_frame_slot(name)
            .ok_or_else(|| format!("internal: nested async binding `{name}` has no frame slot"))?;
        self.clear_async_frame_local_before_store(function, name, slot, ty)?;
        self.builder.build_store(slot, value).unwrap();
        self.mark_async_frame_value_initialized(name, true);
        if matches!(action, AsyncNestedAwaitAction::Assignment { .. }) {
            if let Some(ownership) = self.async_frame_string_ownership(name) {
                self.builder
                    .build_store(ownership, self.context.bool_type().const_int(1, false))
                    .unwrap();
            }
            if let Some(ownership) = self.async_frame_string_array_ownership(name) {
                self.builder
                    .build_store(ownership, self.context.i8_type().const_int(2, false))
                    .unwrap();
            }
        }
        self.store_var(name, slot, ty.clone());
        Ok(())
    }

    pub(super) fn async_owned_string_expression(&self, expression: &Expr) -> bool {
        if self.owned_user_function_call(expression) {
            return true;
        }
        if matches!(expression.kind(), ExprKind::BinOp { op: BinOp::Add, .. })
            && self
                .expr_type_hint(expression)
                .is_some_and(|ty| matches!(transparent_codegen_type(&ty), Type::Str))
        {
            return true;
        }
        if matches!(expression.kind(), ExprKind::TemplateLit(_)) {
            return true;
        }
        // `??` on an optional whose payload is owned-supported always returns a
        // value `emit_null_coalesce` itself claims (`record_owned_native_result`,
        // unconditionally whenever this same check is true there) — mirrored
        // here rather than shared, since that one runs mid-codegen and this one
        // is a read-only predicate over the expression alone.
        //
        // Missing this left the claimed value with nobody to actually free it:
        // the caller above only *forgets* the pending registration by SSA
        // identity, which stops it from being double-counted but does not free
        // anything — the actual `free()` call in `emit_async_cleanup_source_
        // expression` is gated on this predicate recognizing the expression
        // shape, and `BinOp::NullCoalesce` was not one it recognized.
        if let ExprKind::BinOp {
            op: BinOp::NullCoalesce,
            left,
            ..
        } = expression.kind()
        {
            if let Some(Type::Optional(inner)) =
                self.expr_type_hint(left).map(|ty| self.resolve_type(&ty))
            {
                return !inner.is_copy() && self.async_owned_value_supported(&inner);
            }
        }
        let ExprKind::MethodCall {
            object,
            method,
            args,
            ..
        } = expression.kind()
        else {
            return false;
        };
        if owned_string_frame_method(method)
            && self
                .expr_type_hint(object)
                .is_some_and(|ty| matches!(transparent_codegen_type(&ty), Type::Str))
        {
            return true;
        }
        // The automatic data methods that render a value as text. Each builds a
        // fresh string, and the synchronous side already claims it
        // (`record_owned_native_result`); the frame needs the same proof stated
        // as a shape, because inside an `async` function that registration is
        // never made and the release is reconstructed from the initializer
        // alone. Their receiver is an interface value, so the `Str`-receiver
        // branch above never sees them: without this, serializing a value and
        // then awaiting the send of it did not compile.
        if matches!(
            tyrus_core::automatic_data_methods::AutomaticDataMethod::instance(method),
            Some(
                tyrus_core::automatic_data_methods::AutomaticDataMethod::JsonEncode
                    | tyrus_core::automatic_data_methods::AutomaticDataMethod::Debug
            )
        ) && self.automatic_data_method_for(object, method).is_some()
        {
            return true;
        }
        if tyrus_core::async_types::owned_string_handle_method(method)
            && self.expr_type_hint(object).is_some_and(|ty| {
                tyrus_core::native_handles::is_handle_type(transparent_codegen_type(&ty))
            })
        {
            return true;
        }
        if self.numeric_to_string_allocates(object, method, args) {
            return true;
        }
        // A native crypto namespace call (`jwt.sign(...)`,
        // `cipher.aes.decryptText(...)`) is not a string-instance method, so
        // the check above never applies to it — `object` is a namespace, not
        // a `Str`. Its runtime binding is a separate, syntactic ownership
        // proof: `method_returns_owned_string` only admits targets whose
        // codegen returns the call result directly with no borrowed-argument
        // or output-param path.
        self.crypto_call_target(object, method)
            .is_some_and(tyrus_core::crypto::method_returns_owned_string)
    }

    /// Whether `object.method(args)` is a number rendering itself to a string,
    /// which always builds a fresh buffer.
    ///
    /// This is the one ownership proof the async side cannot borrow from the
    /// synchronous side. Inside an `async` function
    /// `record_owned_native_result_with` returns without registering anything —
    /// the frame reconstructs every release from the *shape* of the initializer
    /// instead — so an allocation whose shape no predicate recognizes is never
    /// freed at all. `x.toString()` on an integer or a float was exactly that:
    /// `owned_string_frame_method` covers the string-instance methods and asks
    /// for a `Str` receiver, so a numeric one fell straight through, and
    /// `"tag" + n.toString()` in an `async` loop leaked one buffer per
    /// iteration.
    ///
    /// Both sides now ask this same question, which is what keeps them from
    /// drifting again: the synchronous registration in `emit_method_call` is
    /// gated on it too, so a shape that registers ownership there is a shape
    /// the frame knows how to release here.
    pub(super) fn numeric_to_string_allocates(
        &self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> bool {
        if method != "toString" || !args.is_empty() {
            return false;
        }
        // A `string` receiver renders to an alias of its own buffer and a
        // `boolean` to a static `"true"`/`"false"`; neither allocates.
        self.expr_type_hint(object).is_some_and(|ty| {
            let scalar = transparent_codegen_type(&ty);
            is_integer_type(scalar) || is_float_type(scalar)
        })
    }

    /// Whether `expression` is `receiver.tryRecv()` — a call that hands the
    /// caller the message box the sender allocated, rather than borrowing it.
    pub(super) fn owned_channel_receive_expression(&self, expression: &Expr) -> bool {
        let ExprKind::MethodCall { object, method, .. } = expression.kind() else {
            return false;
        };
        method == "tryRecv"
            && self
                .expr_type_hint(object)
                .map(|ty| self.resolve_type(&ty))
                .is_some_and(|ty| {
                    matches!(transparent_codegen_type(&ty), Type::Apply { name, args }
                        if name == "Receiver" && args.len() == 1)
                })
    }

    pub(super) fn owned_user_function_call(&self, expression: &Expr) -> bool {
        let ExprKind::FnCall {
            callee,
            type_args,
            args,
        } = expression.kind()
        else {
            return false;
        };
        if self.async_functions.contains(callee) {
            return false;
        }
        if let Some(ty) = self
            .fn_signatures
            .get(callee)
            .map(|(_, ty)| self.resolve_type(ty))
        {
            return self.async_owned_value_supported(&ty);
        }
        // `fn_signatures` is keyed by concrete function name, so a call to a
        // generic function (`identity(...)`) is invisible here: the callee is
        // still the bare generic name (`identity`), never the mangled
        // per-instantiation symbol `specialize_generic_function` registers.
        // Every check built on this predicate silently treated a generic
        // call's result as unprovable, so nothing ever claimed what it
        // returned. `expr_type_hint` does not resolve a generic call's
        // concrete return type either (confirmed empirically: it answers
        // `None` here), so the substitution is re-derived directly —
        // read-only, mirroring exactly what `specialize_generic_function`
        // computes, without creating or caching a specialization.
        if let Some(ty) = self.generic_call_return_type(callee, type_args, args) {
            return self.async_owned_value_supported(&ty);
        }
        false
    }

    /// The concrete, substituted return type a generic call would produce —
    /// the read-only half of `specialize_generic_function`'s inference, used
    /// by ownership predicates that only need the type, never the codegen'd
    /// function.
    pub(super) fn generic_call_return_type(
        &self,
        name: &str,
        type_args: &[Type],
        args: &[Expr],
    ) -> Option<Type> {
        let definition = self.generic_fns.get(name)?;
        if !type_args.is_empty() && type_args.len() != definition.type_params.len() {
            return None;
        }
        let mut substitutions = HashMap::new();
        for (parameter, concrete) in definition.type_params.iter().zip(type_args) {
            substitutions.insert(parameter.name.clone(), self.resolve_type(concrete));
        }
        for (parameter, argument) in definition.params.iter().zip(args) {
            if let Some(actual) = self.codegen_expr_type(argument) {
                infer_codegen_generics(&parameter.ty, &actual, &mut substitutions).ok()?;
            }
        }
        for parameter in &definition.type_params {
            if !substitutions.contains_key(&parameter.name) {
                return None;
            }
        }
        Some(substitute_type(&definition.ret_type, &substitutions))
    }

    /// Whether `expression` is a call to an array method proven to build a
    /// fresh, independently-owned allocation (`array_method_allocates`) — the
    /// array-receiver sibling of `owned_user_function_call`. Needed so a
    /// chained allocating call (`arr.slice(a, b).slice(c, d)`,
    /// `arr.splitAt(i)[j].splitAt(k)`) is recognized as an owned source too:
    /// without this, `VarDecl`'s "nested owned" path (taken whenever the
    /// receiver's own call result is *also* still separately pending) cloned
    /// the bound value correctly but never freed the original it cloned
    /// from, because nothing here recognized a `MethodCall` as a provable
    /// allocation — only a plain user function call was.
    pub(super) fn owned_array_method_call(&self, expression: &Expr) -> bool {
        matches!(
            expression.kind(),
            ExprKind::MethodCall { method, .. } if tyrus_core::async_types::array_method_allocates(method)
        )
    }

    /// Whether `expression` is an algorithm method that hands back a freshly
    /// allocated value (currently `getSuffixArray`), on an algorithm-typed
    /// receiver. The async-cleanup path needs this to know the source is
    /// owned when a chained receiver — a constructor call registering its own
    /// pending result — pushes a `SuffixTree`-bound binding onto the nested
    /// clone path: `emit_async_cleanup_source_expression` otherwise drops the
    /// source's pending entry without freeing its buffer.
    pub(super) fn owned_algorithm_method_call(&self, expression: &Expr) -> bool {
        matches!(
            expression.kind(),
            ExprKind::MethodCall { object, method, .. }
                if crate::methods::algorithm_method_allocates(method)
                    && self.expr_type_hint(object).is_some_and(|ty| {
                        crate::helpers::is_algorithm_value_type(&ty)
                    })
        )
    }

    pub(super) fn async_owned_copy_array_expression(&self, expression: &Expr) -> bool {
        if let ExprKind::MethodCall { object, method, .. } = expression.kind() {
            if tyrus_core::async_types::owned_array_handle_method(method)
                && self.expr_type_hint(object).is_some_and(|ty| {
                    tyrus_core::native_handles::is_handle_type(transparent_codegen_type(&ty))
                })
            {
                return true;
            }
        }
        self.owned_user_function_call(expression)
            || matches!(expression.kind(), ExprKind::ArrayLit(_))
            || matches!(expression.kind(), ExprKind::ArrayRepeat { .. })
            || matches!(
                expression.kind(),
                ExprKind::MethodCall { method, .. } if owned_copy_array_frame_method(method)
            )
    }

    fn async_owned_string_array_expression(&self, expression: &Expr) -> bool {
        self.owned_user_function_call(expression)
            || matches!(
                expression.kind(),
                ExprKind::MethodCall { object, method, .. }
                    if owned_string_array_frame_method(method)
                        && self.expr_type_hint(object).is_some_and(|ty| {
                            matches!(transparent_codegen_type(&ty), Type::Str | Type::Regex)
                                || matches!(transparent_codegen_type(&ty), Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str))
                        })
            )
    }

    /// An array literal whose every element is individually a provable
    /// allocation (`["a".toUpperCase(), "b".toUpperCase()]`) needs the same
    /// full drop as a method call that returns an owned array: each element
    /// is a fresh string of its own, not shared with anything static the way
    /// `static_string_array_frame_literal`'s all-`StrLit` shape is. Missing
    /// this left a `string[]` field built this way — inside an object
    /// literal returned by a plain function, say — leaking both its buffer
    /// and every element, since neither existing mode recognized it.
    fn owned_string_array_literal_expression(&self, expression: &Expr) -> bool {
        matches!(
            expression.kind(),
            ExprKind::ArrayLit(values)
                if values.iter().all(|value| self.async_owned_string_expression(value))
        )
    }

    pub(super) fn async_string_array_ownership_mode(&self, expression: &Expr) -> Option<u64> {
        if static_string_array_frame_literal(expression) {
            Some(1)
        } else if self.async_owned_string_array_expression(expression)
            || self.owned_string_array_literal_expression(expression)
        {
            Some(2)
        } else if matches!(expression.kind(), ExprKind::ArrayLit(_))
            || matches!(expression.kind(), ExprKind::ArrayRepeat { .. })
        {
            // An array literal whose elements are neither all-static nor all
            // provably fresh allocations — `[value]` wrapping a bare
            // parameter reference, most commonly, whose own provenance is a
            // separate question this local check cannot answer. The literal
            // still built its own buffer fresh, unconditionally, so freeing
            // just that buffer (mode 1's behavior) is always correct here:
            // it is a wholly separate allocation from whatever the element
            // itself turns out to be, and never double-frees anything else's
            // own tracking of that element.
            Some(1)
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

    fn async_copy_object_expression(&self, ty: &Type, expression: &Expr) -> bool {
        let ExprKind::ObjectLit(values) = expression.kind() else {
            return false;
        };
        self.async_object_fields(ty).is_some_and(|fields| {
            fields.iter().all(|field| {
                !field.optional
                    && self.resolve_type(&field_storage_type(field)).is_copy()
                    && values.iter().any(|(name, _)| name == &field.name)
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

    pub(super) fn lit_underlying_type(&self, expr: &Expr) -> Type {
        match expr.kind() {
            ExprKind::StrLit(_) => Type::Str,
            ExprKind::RegexLit { .. } => Type::Regex,
            ExprKind::IntLit(_) => Type::I32,
            ExprKind::UIntLit(_) => Type::U128,
            ExprKind::FloatLit(_) => Type::F64,
            ExprKind::BoolLit(_) => Type::Bool,
            ExprKind::Null | ExprKind::None => Type::Never,
            _ => Type::Never,
        }
    }

    fn type_query_underlying_type(&self, expr: &Expr) -> Type {
        // typeof expr at the type level (type T = typeof someVar) resolves
        // to the static type of the expression. Fallback to Str for runtime typeof.
        match expr.kind() {
            ExprKind::Ident(name) => self.load_var(name).map(|(_, ty)| ty).unwrap_or(Type::Str),
            _ => Type::Str,
        }
    }

    // ── Tagged union helpers ──────────────────────────────────────────────────

    /// Create the LLVM struct type for a tagged union.
    ///
    /// LLVM spells the tag byte as `i8`; it is used as an unsigned internal
    /// tag. The payload is opaque, word-aligned storage large enough for every
    /// variant. Using the largest variant's structural type here is unsound:
    /// bytes that are padding for that variant can hold live fields of a
    /// smaller, differently laid-out variant, and LLVM may replace those bytes
    /// with `undef` when the aggregate crosses a call, return, or phi.
    pub(super) fn union_llvm_type(&self, variants: &[Type]) -> StructType<'ctx> {
        self.context.struct_type(
            &[
                self.context.i8_type().into(),
                self.union_payload_type(variants),
            ],
            false,
        )
    }

    fn union_payload_type(&self, variants: &[Type]) -> BasicTypeEnum<'ctx> {
        if Self::union_is_payload_free(variants) {
            return self.context.i64_type().array_type(0).into();
        }
        let largest_size = variants
            .iter()
            .map(|variant| self.type_layout(variant).0)
            .max()
            .unwrap_or(8);
        let largest_align = variants
            .iter()
            .map(|variant| self.type_layout(variant).1)
            .max()
            .unwrap_or(8);
        // The payload is a byte bag, but a bag of `i64` is only 8-aligned, and
        // a variant holding a `decimal` needs 16. Storing one through a cast
        // pointer into an under-aligned bag is undefined behaviour, and it
        // reads back as garbage rather than failing: the value simply is not
        // where the load looks for it.
        if largest_align >= 16 {
            let words = largest_size.div_ceil(16).max(1) as u32;
            return self.context.i128_type().array_type(words).into();
        }
        let words = largest_size.div_ceil(8).max(1) as u32;
        self.context.i64_type().array_type(words).into()
    }

    /// Whether a union's tag already says everything about the value, so it
    /// needs no payload at all.
    ///
    /// A union of literal types is the case: in `"active" | "inactive" |
    /// "pending"` a tag of `1` does not merely say *which* variant is live, it
    /// says the text is `"inactive"` — the value is written in the type. Every
    /// variant being a literal is what makes that true, so a single non-literal
    /// variant (`i32 | "none"`) puts the payload back.
    ///
    /// The saving is not small. Sized by the largest variant, the payload of a
    /// string-literal union is 16 bytes, which the tag rounds up to 24; without
    /// it the union is one byte. A field of one inside an interface used to
    /// cost more than the rest of the interface put together.
    pub(super) fn union_is_payload_free(variants: &[Type]) -> bool {
        !variants.is_empty()
            && variants
                .iter()
                .all(|variant| matches!(variant, Type::Lit(_)))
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

        // A payload-free union is finished: the tag is the value.
        if Self::union_is_payload_free(variants) {
            return Ok(());
        }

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
        // A ternary has no single variant: each branch has its own. Building it
        // as one value tagged whatever the *ternary* looked like picked the
        // first variant for both branches, which under the payload-free
        // representation is the wrong value outright.
        if let ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } = expr.kind()
        {
            let function = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
                .ok_or("internal: union ternary outside function")?;
            let condition = self.emit_condition_value(cond)?;
            let then_block = self
                .context
                .append_basic_block(function, "union.ternary.then");
            let else_block = self
                .context
                .append_basic_block(function, "union.ternary.else");
            let merge = self
                .context
                .append_basic_block(function, "union.ternary.merge");
            self.builder
                .build_conditional_branch(condition, then_block, else_block)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(then_block);
            let (then_value, _) = self.build_union_value(variants, then_expr, name)?;
            let then_from = self
                .builder
                .get_insert_block()
                .ok_or("internal: union ternary then-branch left no block")?;
            self.builder
                .build_unconditional_branch(merge)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(else_block);
            let (else_value, _) = self.build_union_value(variants, else_expr, name)?;
            let else_from = self
                .builder
                .get_insert_block()
                .ok_or("internal: union ternary else-branch left no block")?;
            self.builder
                .build_unconditional_branch(merge)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(merge);
            let phi = self
                .builder
                .build_phi(self.union_llvm_type(variants), name)
                .map_err(|error| error.to_string())?;
            phi.add_incoming(&[
                (&then_value as &dyn inkwell::values::BasicValue, then_from),
                (&else_value as &dyn inkwell::values::BasicValue, else_from),
            ]);
            return Ok((phi.as_basic_value(), Type::Union(variants.to_vec())));
        }
        // The expression is already a value of this union — a binding, a call
        // result. Re-tagging it would ask which variant it *is*, which is a
        // run-time fact; it already carries the answer.
        if self
            .expr_type_hint(expr)
            .map(|hint| self.resolve_type(&hint))
            .is_some_and(|hint| {
                matches!(transparent_codegen_type(&hint), Type::Union(existing) if existing == variants)
            })
        {
            let value = self.emit_expr(expr)?;
            return Ok((value, Type::Union(variants.to_vec())));
        }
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
        // Nothing was stored, because the tag carried the whole value. The
        // caller always names the variant it wants, and that name *is* the
        // value: reading the payload of `"inactive"` is emitting `"inactive"`.
        if Self::union_is_payload_free(variants) {
            return self.const_literal_type_value(variant_ty, name);
        }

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

    /// The value a literal type names, as a constant.
    ///
    /// A literal type carries its own value — `Type::Lit` wraps the very
    /// expression that was written — so this needs no memory and no context.
    /// It is what lets a union of literals drop its payload: the tag says which
    /// variant, and the variant says the rest.
    fn const_literal_type_value(
        &self,
        variant_ty: &Type,
        name: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let Type::Lit(literal) = variant_ty else {
            return Err(format!(
                "internal: `{variant_ty}` is not a literal type, so it has no constant value"
            ));
        };
        match literal.kind() {
            ExprKind::StrLit(text) => Ok(self.const_string_abi(text, "str")),
            ExprKind::BoolLit(value) => Ok(self
                .context
                .bool_type()
                .const_int(u64::from(*value), false)
                .into()),
            ExprKind::IntLit(value) => Ok(self
                .llvm_type(variant_ty)
                .into_int_type()
                .const_int(*value as u64, true)
                .into()),
            ExprKind::UIntLit(value) => Ok(self
                .llvm_type(variant_ty)
                .into_int_type()
                .const_int(*value as u64, false)
                .into()),
            ExprKind::FloatLit(value) => Ok(self
                .llvm_type(variant_ty)
                .into_float_type()
                .const_float(value.value())
                .into()),
            other => Err(format!(
                "internal: literal type `{other:?}` has no constant value for `{name}`"
            )),
        }
    }

    fn union_payload_slot(
        &self,
        variants: &[Type],
        union_ptr: PointerValue<'ctx>,
        variant_ty: &Type,
        name: &str,
    ) -> Result<PointerValue<'ctx>, String> {
        if Self::union_is_payload_free(variants) {
            return Err("internal: a union of literal types has no payload to address".to_string());
        }
        let union_ty = self.union_llvm_type(variants);
        let payload_ptr = self
            .builder
            .build_struct_gep(union_ty, union_ptr, 1, "union.payload")
            .map_err(|error| format!("union payload gep: {error}"))?;
        self.builder
            .build_pointer_cast(
                payload_ptr,
                basic_type_to_ptr_type(self.llvm_type(variant_ty)),
                name,
            )
            .map_err(|error| format!("union payload cast: {error}"))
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

    /// The common underlying type of a payload-free union, when it has one.
    ///
    /// `"active" | "inactive" | "pending"` is a `string` whichever variant is
    /// live. That is what lets a member access on the union answer the same as
    /// the member access on the type its literals belong to.
    pub(super) fn payload_free_union_underlying(&self, ty: &Type) -> Option<(Vec<Type>, Type)> {
        let resolved = self.resolve_type(ty);
        let Type::Union(variants) = transparent_codegen_type(&resolved) else {
            return None;
        };
        if !Self::union_is_payload_free(variants) {
            return None;
        }
        let mut common: Option<Type> = None;
        for variant in variants {
            let Type::Lit(literal) = variant else {
                return None;
            };
            let underlying = match literal.kind() {
                ExprKind::StrLit(_) => Type::Str,
                ExprKind::BoolLit(_) => Type::Bool,
                _ => return None,
            };
            match &common {
                None => common = Some(underlying),
                Some(existing) if *existing == underlying => {}
                Some(_) => return None,
            }
        }
        common.map(|underlying| (variants.clone(), underlying))
    }

    /// The value a payload-free union holds, as its underlying type.
    ///
    /// Built as a chain of `select`s rather than blocks: every arm is a
    /// constant, so there is nothing to guard against evaluating and no reason
    /// to branch. The last variant is the base of the chain, which is why no
    /// arm is needed for "the tag matches nothing" — it cannot.
    pub(super) fn emit_union_underlying_value(
        &mut self,
        union_value: BasicValueEnum<'ctx>,
        variants: &[Type],
        name: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let (last, rest) = variants
            .split_last()
            .ok_or("internal: a union has at least one variant")?;
        let tag = self
            .builder
            .build_extract_value(union_value.into_struct_value(), 0, "union.underlying.tag")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let mut value = self.const_literal_type_value(last, name)?;
        for (index, variant) in rest.iter().enumerate().rev() {
            let is_variant = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    self.context.i8_type().const_int(index as u64, false),
                    &format!("union.underlying.is.{index}"),
                )
                .map_err(|error| error.to_string())?;
            let candidate = self.const_literal_type_value(variant, name)?;
            value = self
                .builder
                .build_select(is_variant, candidate, value, name)
                .map_err(|error| error.to_string())?;
        }
        Ok(value)
    }

    /// Register a user-declared interface, choosing where its fields are stored.
    ///
    /// The source order is kept in `declared_interfaces` for the paths that
    /// present fields to a human; `interfaces` receives the storage order, which
    /// is what the LLVM struct type is built from. Every site that turns a field
    /// name into a position reads `interfaces`, so it follows the permutation
    /// without knowing one happened.
    ///
    /// An interface the runtime also knows is left exactly as declared: its
    /// field order is an ABI contract with a `#[repr(C)]` struct on the other
    /// side of the call, and permuting it would not fail — it would read the
    /// neighbouring field and carry on.
    pub(super) fn register_interface(&mut self, name: String, fields: Vec<Field>) {
        if self.native_layout_interfaces.contains(&name) {
            self.interfaces.insert(name, fields);
            return;
        }
        let stored = self.storage_order(&fields);
        self.declared_interfaces.insert(name.clone(), fields);
        self.interfaces.insert(name, stored);
    }

    /// The fields of a struct type in the order the source declared them.
    ///
    /// Falls back to the stored order for a type that was never permuted — a
    /// native interface, or a structural `Type::Object`, whose declared order
    /// *is* its storage order.
    pub(super) fn declared_fields(&self, ty: &Type) -> Option<Vec<Field>> {
        let resolved = self.resolve_type(ty);
        match transparent_codegen_type(&resolved) {
            Type::Named(name) => self
                .declared_interfaces
                .get(name.as_str())
                .or_else(|| self.interfaces.get(name.as_str()))
                .cloned(),
            Type::Object(fields) => Some(fields.clone()),
            _ => None,
        }
    }

    /// The same fields, each paired with the index it is stored at.
    ///
    /// This is the pair a presentation path needs: walk in declared order, read
    /// from the storage position.
    pub(super) fn declared_fields_with_index(&self, ty: &Type) -> Option<Vec<(u32, Field)>> {
        let declared = self.declared_fields(ty)?;
        declared
            .into_iter()
            .map(|field| {
                self.struct_field_index(ty, &field.name)
                    .map(|index| (index, field))
            })
            .collect()
    }

    /// Sort fields widest-alignment-first, so the padding a narrow field would
    /// otherwise force in front of a wide one disappears.
    ///
    /// `{ flag: boolean; id: i64; small: u8; amount: f64 }` written that way is
    /// seven bytes of padding out of twenty-four; stored widest-first it is one.
    /// The sort is stable, so fields that want the same alignment stay in the
    /// order they were written.
    fn storage_order(&self, fields: &[Field]) -> Vec<Field> {
        let mut stored = fields.to_vec();
        stored.sort_by_key(|field| {
            let mut seen = HashSet::new();
            let (align, size) = self.layout_weight(&field_storage_type(field), &mut seen);
            std::cmp::Reverse((align, size))
        });
        stored
    }

    /// A field type's `(alignment, size)` in bytes, as far as it can be known
    /// without asking LLVM for a layout that may not exist yet.
    ///
    /// This only has to rank fields, never to predict the final struct size, so
    /// an aggregate it cannot see through is treated as pointer-aligned. A type
    /// it gets wrong costs some padding; it cannot cost correctness, because
    /// every reader takes the order from the same list this produces.
    fn layout_weight(&self, ty: &Type, seen: &mut HashSet<String>) -> (u32, u32) {
        let resolved = self.resolve_type(ty);
        let pointer = (8, 8);
        match transparent_codegen_type(&resolved) {
            Type::Bool | Type::I8 | Type::U8 => (1, 1),
            Type::I16 | Type::U16 => (2, 2),
            Type::I32 | Type::U32 | Type::F32 | Type::Char => (4, 4),
            Type::I64 | Type::U64 | Type::F64 | Type::Isize | Type::Usize => (8, 8),
            Type::I128 | Type::U128 | Type::F128 => (16, 16),
            // `{ i128, i32 }`, so the wide member sets the alignment.
            Type::Decimal => (16, 32),
            // `{ ptr, len, cap }` and the sixteen-byte string representation.
            Type::Array(_) => (8, 24),
            Type::Str | Type::Regex => (8, 16),
            Type::Range(element) => {
                let (align, size) = self.layout_weight(element, seen);
                (align.max(1), size * 2 + 1)
            }
            Type::Tuple(elements) => {
                let mut align = 1;
                let mut size = 0;
                for element in elements {
                    let (element_align, element_size) = self.layout_weight(element, seen);
                    align = align.max(element_align);
                    size += element_size;
                }
                (align, size)
            }
            Type::Object(fields) => self.aggregate_weight(&fields.clone(), seen),
            Type::Named(name) => {
                // A cycle can only run through a pointer, and a pointer is where
                // the recursion stops anyway — but guard it so a malformed
                // program cannot spin here.
                if !seen.insert(name.clone()) {
                    return pointer;
                }
                match self.interfaces.get(name.as_str()) {
                    Some(fields) => self.aggregate_weight(&fields.clone(), seen),
                    None => pointer,
                }
            }
            _ => pointer,
        }
    }

    fn aggregate_weight(&self, fields: &[Field], seen: &mut HashSet<String>) -> (u32, u32) {
        let mut align = 1;
        let mut size = 0;
        for field in fields {
            let (field_align, field_size) = self.layout_weight(&field_storage_type(field), seen);
            align = align.max(field_align);
            size += field_size;
        }
        (align, size)
    }

    /// The position of `field` inside a struct type's LLVM layout, when the
    /// type is a struct that has that field.
    ///
    /// Shared by the dot form and the literal-index form so the two cannot
    /// disagree about where a field lives — `row.name` and `row["name"]` are
    /// the same access written two ways, and both are a fixed offset.
    pub(super) fn struct_field_index(&self, ty: &Type, field: &str) -> Option<u32> {
        let resolved = self.resolve_type(ty);
        match transparent_codegen_type(&resolved) {
            Type::Named(name) => self
                .interfaces
                .get(name.as_str())?
                .iter()
                .position(|candidate| candidate.name == field)
                .map(|index| index as u32),
            Type::Object(fields) => fields
                .iter()
                .position(|candidate| candidate.name == field)
                .map(|index| index as u32),
            _ => None,
        }
    }

    /// The declared type of a struct field, alongside
    /// [`struct_field_index`](Self::struct_field_index).
    pub(super) fn struct_field_type(&self, ty: &Type, field: &str) -> Option<Type> {
        let resolved = self.resolve_type(ty);
        let fields = match transparent_codegen_type(&resolved) {
            Type::Named(name) => self.interfaces.get(name.as_str())?,
            Type::Object(fields) => fields,
            _ => return None,
        };
        fields
            .iter()
            .find(|candidate| candidate.name == field)
            .map(|candidate| self.resolve_type(&field_storage_type(candidate)))
    }

    /// Map a variant index to its type string for `typeof`.
    /// The string `typeof` answers for a value of `variant`.
    ///
    /// Shared with the type checker, which decides whether a comparison against
    /// this string narrows. They used to be two tables, and the one here was
    /// missing `decimal`: the checker accepted the narrowing and the runtime
    /// could never produce the string it compared against.
    pub(super) fn type_string_for_variant(variant: &Type) -> String {
        tyrus_core::typeof_name::typeof_name(transparent_codegen_type(variant))
    }

    /// Emit a runtime switch on the union tag to return the type string.
    pub(super) fn emit_union_typeof(
        &self,
        union_ptr: PointerValue<'ctx>,
        variants: &[Type],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let tag = self.load_union_tag(variants, union_ptr)?;
        let string_ty = self.string_abi_type();
        let i8_ty = self.context.i8_type();

        // Alloca to hold the resulting type name, which is a whole string
        // value now rather than a pointer to one.
        let result_alloca = self
            .builder
            .build_alloca(string_ty, "typeof.result")
            .unwrap();
        let unknown_str = self
            .const_string_abi("unknown", "typeof.default")
            .into_struct_value();
        self.builder
            .build_store(result_alloca, unknown_str)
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
            let name = Self::type_string_for_variant(&variants[i]);
            let str_val = self.const_string_named(&name, &format!("typeof.str.{}", i));
            self.builder.build_store(result_alloca, str_val).unwrap();
            self.builder.build_unconditional_branch(merge_bb).unwrap();

            cmp_prev = cmp_next;
        }

        self.builder.position_at_end(merge_bb);
        self.builder
            .build_load(string_ty, result_alloca, "typeof.result.load")
            .map_err(|e| format!("typeof result load: {e}"))
    }

    // ── LLVM type helpers ─────────────────────────────────────────────────────

    pub(super) fn usize_type(&self) -> IntType<'ctx> {
        match self.target {
            CompileTarget::Wasm => self.context.i32_type(),
            CompileTarget::Native => self.context.i64_type(),
        }
    }

    /// Truncate an `i64` value (the width LLVM's `sizeof` always returns) to
    /// the target's pointer-sized integer (`usize_type`). On x86_64 this is a
    /// no-op; on wasm32 it truncates to `i32`.
    pub(super) fn truncate_to_usize(&self, val: IntValue<'ctx>) -> IntValue<'ctx> {
        let target = self.usize_type();
        if val.get_type() == target {
            val
        } else {
            self.builder
                .build_int_truncate(val, target, "usize.trunc")
                .unwrap()
        }
    }

    /// Widen a pointer-sized integer (`usize_type`) to `i64`, the width the
    /// rest of codegen does index and length arithmetic in. Inverse of
    /// [`Self::truncate_to_usize`]: a no-op on x86_64, a zero-extend on wasm32.
    ///
    /// Lengths and capacities are stored pointer-sized inside the array struct,
    /// so every read has to come back through here before being combined with
    /// an `i64` index or constant — otherwise the emitted IR mixes widths and
    /// fails verification (which is what happened to every functional array
    /// method on the wasm target).
    pub(super) fn extend_to_i64(&self, val: IntValue<'ctx>) -> IntValue<'ctx> {
        let target = self.context.i64_type();
        if val.get_type() == target {
            val
        } else {
            self.builder
                .build_int_z_extend(val, target, "usize.zext")
                .unwrap()
        }
    }

    /// Declare `malloc` with the correct `size_t` width for the current
    /// compilation target and truncate `size` to match.
    pub(super) fn declare_malloc(
        &self,
        size: IntValue<'ctx>,
    ) -> (FunctionValue<'ctx>, IntValue<'ctx>) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let f = self.declare_libc_fn("malloc", &[self.usize_type().into()], Some(pointer.into()));
        (f, self.truncate_to_usize(size))
    }

    /// Declare `calloc` with the correct `size_t` width for the current
    /// compilation target and truncate both arguments to match.
    pub(super) fn declare_calloc(
        &self,
        nmemb: IntValue<'ctx>,
        size: IntValue<'ctx>,
    ) -> (FunctionValue<'ctx>, IntValue<'ctx>, IntValue<'ctx>) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let usize_type = self.usize_type();
        let f = self.declare_libc_fn(
            "calloc",
            &[usize_type.into(), usize_type.into()],
            Some(pointer.into()),
        );
        (
            f,
            self.truncate_to_usize(nmemb),
            self.truncate_to_usize(size),
        )
    }

    /// A stack slot, always placed at the top of the enclosing function.
    ///
    /// An `alloca` is a stack allocation *when it runs*, and the stack it takes
    /// is not given back until the function returns. One emitted inside a loop
    /// therefore allocates on every iteration — and a loop that runs two
    /// hundred thousand times overflows the stack, crashing inside the
    /// allocator with a backtrace that names neither the loop nor the `alloca`.
    ///
    /// LLVM only promotes allocas it finds in the entry block, so putting them
    /// there is also what lets them become registers instead of memory. Both
    /// reasons point the same way, which is why this exists rather than a rule
    /// that every caller has to remember.
    pub(super) fn entry_alloca<T: inkwell::types::BasicType<'ctx>>(
        &self,
        ty: T,
        name: &str,
    ) -> Result<PointerValue<'ctx>, String> {
        let entry = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .and_then(|function| function.get_first_basic_block())
            .ok_or("internal: a stack slot needs an enclosing function")?;
        // A builder of its own, rather than moving this one and putting it
        // back: the caller is mid-emission, and an early return between the
        // two halves of a save/restore would leave it writing into the entry
        // block.
        let builder = self.context.create_builder();
        match entry.get_first_instruction() {
            Some(first) => builder.position_before(&first),
            None => builder.position_at_end(entry),
        }
        builder
            .build_alloca(ty, name)
            .map_err(|error| error.to_string())
    }

    pub(super) fn heap_alloc(
        &self,
        ty: BasicTypeEnum<'ctx>,
        name: &str,
    ) -> Result<PointerValue<'ctx>, String> {
        let size = ty
            .size_of()
            .ok_or_else(|| format!("error: `{name}` has no native allocation size"))?;
        let (malloc, size) = self.declare_malloc(size);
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
            Type::Decimal => self
                .context
                .struct_type(
                    &[
                        self.context.i128_type().into(),
                        self.context.i32_type().into(),
                    ],
                    false,
                )
                .into(),
            Type::Bool => self.context.bool_type().into(),
            // A Unicode scalar value fits in 32 bits, like Rust's `char`.
            Type::Char => self.context.i32_type().into(),
            Type::Apply { name, args }
                if matches!(
                    name.as_str(),
                    "Promise"
                        | "JoinHandle"
                        | "Sender"
                        | "Receiver"
                        | "Mutex"
                        | "MutexGuard"
                        | "RwLock"
                        | "RwReadGuard"
                        | "RwWriteGuard"
                        | "ReadableStream"
                        | "WritableStream"
                ) && args.len() == 1 =>
            {
                self.context
                    .ptr_type(inkwell::AddressSpace::default())
                    .into()
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                    && args.len() == 2 =>
            {
                self.context
                    .ptr_type(inkwell::AddressSpace::default())
                    .into()
            }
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
                if tyrus_core::native_handles::is_opaque_handle_name(name) {
                    return self
                        .context
                        .ptr_type(inkwell::AddressSpace::default())
                        .into();
                }
                // Algebraic enum: generate a tagged union struct.
                if let Some(enum_info) = self.enums.get(name) {
                    if enum_info.is_algebraic {
                        return self.enum_llvm_type(name, enum_info);
                    }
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
            // A `string` is the sixteen-byte representation; `Regex` shares it,
            // because a pattern is text. An `Optional` is still a pointer to a
            // box, whatever it boxes.
            Type::Str | Type::Regex => self.string_type().into(),
            Type::Optional(_) | Type::Generic(_) => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .into(),
            // A dynamic map or set is an opaque runtime handle (a single pointer).
            Type::Map(_, _)
            | Type::Set(_)
            | Type::BinaryHeap(_)
            | Type::BinomialHeap(_)
            | Type::UnionFind(_)
            | Type::Counter(_)
            | Type::Deque(_)
            | Type::FenwickTree
            | Type::BubbleSort
            | Type::SegmentTree
            | Type::SparseTable
            | Type::SegmentTreeLazy
            | Type::BitSet
            | Type::Trie
            | Type::SuffixTree
            | Type::Lca
            | Type::Hld
            | Type::Centroid
            | Type::BloomFilter
            | Type::LinkedList(_)
            | Type::DoubleLinkedList(_)
            | Type::AvlTree(_)
            | Type::RedBlackTree(_)
            | Type::SplayTree(_)
            | Type::Treap(_)
            | Type::SortedSet(_)
            | Type::SkipList(_)
            | Type::SortedMap(_, _)
            | Type::Graph(_, _) => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .into(),
            // A Range is a Copy, stack-only `{ start, end, inclusive }` struct —
            // no heap, no ownership, no runtime handle.
            Type::Range(element) => {
                let element = self.llvm_type(element);
                self.context
                    .struct_type(&[element, element, self.context.bool_type().into()], false)
                    .into()
            }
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
            Type::Result { success, error } => self
                .union_llvm_type(&[success.as_ref().clone(), error.as_ref().clone()])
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

    /// Generate the LLVM type for an algebraic enum (tagged union).
    /// The layout is: { i8 tag, [largest_variant_size x i8] payload }
    fn enum_llvm_type(
        &self,
        _name: &str,
        enum_info: &tyrus_core::ast::ResolvedEnum,
    ) -> BasicTypeEnum<'ctx> {
        // Find the largest variant payload size.
        let mut max_payload_size = 0;
        for member_kind in &enum_info.member_kinds {
            match member_kind {
                EnumPayload::Unit => {}
                EnumPayload::Tuple(types) => {
                    let size: u64 = types
                        .iter()
                        .map(|ty| self.type_layout(ty).0 as u64)
                        .sum::<u64>();
                    max_payload_size = max_payload_size.max(size);
                }
                EnumPayload::Struct(fields) => {
                    let size: u64 = fields
                        .iter()
                        .map(|field| self.type_layout(&field.ty).0 as u64)
                        .sum::<u64>();
                    max_payload_size = max_payload_size.max(size);
                }
            }
        }

        // Tag is i8 (up to 256 variants).
        let tag_ty = self.context.i8_type();
        // Payload is an array of i8 bytes (aligned to the largest variant).
        let payload_ty = self.context.i8_type().array_type(max_payload_size as u32);

        self.context
            .struct_type(&[tag_ty.into(), payload_ty.into()], false)
            .into()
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
            Type::Decimal => self.llvm_type(ty).const_zero(),
            // A `string` zero value is the null *value*, not a null pointer:
            // the representation carries lengths beside the pointer, so the
            // pointer alone no longer describes it.
            Type::Str => self.null_string().into(),
            Type::Ref(_) | Type::MutRef(_) => self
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
            | Type::Optional(_)
            | Type::Generic(_) => (8, 8),
            // Pointer plus both lengths, in two registers.
            Type::Str | Type::Regex => (16, 8),
            Type::I128 | Type::U128 | Type::F128 => (16, 16),
            Type::Decimal => (32, 16),
            Type::F64 => (8, 8),
            Type::Map(_, _)
            | Type::Set(_)
            | Type::BinaryHeap(_)
            | Type::BinomialHeap(_)
            | Type::UnionFind(_)
            | Type::Counter(_)
            | Type::Deque(_)
            | Type::FenwickTree
            | Type::BubbleSort
            | Type::SegmentTree
            | Type::SparseTable
            | Type::SegmentTreeLazy
            | Type::BitSet
            | Type::Trie
            | Type::SuffixTree
            | Type::Lca
            | Type::Hld
            | Type::Centroid
            | Type::BloomFilter
            | Type::LinkedList(_)
            | Type::DoubleLinkedList(_)
            | Type::AvlTree(_)
            | Type::RedBlackTree(_)
            | Type::SplayTree(_)
            | Type::Treap(_)
            | Type::SortedSet(_)
            | Type::SkipList(_)
            | Type::SortedMap(_, _)
            | Type::Graph(_, _) => (8, 8),
            Type::Range(element) => {
                let element = element.as_ref().clone();
                self.aggregate_layout([element.clone(), element, Type::Bool].iter())
            }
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
                if name == "HttpRouter" || name == "HttpServer" || name == "DigestStream" {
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
            Type::Result { success, error } => self.type_layout(&Type::Union(vec![
                success.as_ref().clone(),
                error.as_ref().clone(),
            ])),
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
            // Algebraic enums (with tuple/struct variants) stay as Type::Named.
            Type::Named(name) if self.enums.contains_key(name) => {
                let enum_info = &self.enums[name];
                if enum_info.is_algebraic {
                    substituted
                } else {
                    enum_info.repr.clone()
                }
            }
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

    /// Resolves a `tyrus:*` native constant (a plain value export, not a
    /// function) to its LLVM value. Each constant is known at codegen-build
    /// time, so it is embedded directly — no runtime call. Add a new arm here
    /// for every native constant registered in a module's `*_builtins()` in
    /// `tyrus-core` (`crate::module_loader::ExportInfo` whose `ty` is not
    /// `Type::Function`), keyed by the same mangled `target` name.
    pub(super) fn emit_native_constant(&self, target: &str) -> Option<BasicValueEnum<'ctx>> {
        let value = match target {
            "__tyrus_os_EOL" => {
                if cfg!(windows) {
                    "\r\n"
                } else {
                    "\n"
                }
            }
            _ => return None,
        };
        // A native constant such as `os.EOL` is a `string` value, so it is
        // emitted as one rather than as a bare C pointer.
        Some(self.const_string_named(value, "native_const").into())
    }

    pub(super) fn declare_libc_fn(
        &self,
        name: &str,
        params: &[BasicTypeEnum<'ctx>],
        return_type: Option<BasicTypeEnum<'ctx>>,
    ) -> FunctionValue<'ctx> {
        let params: Vec<_> = params.iter().map(|ty| (*ty).into()).collect();
        let function_type = match return_type {
            Some(ty) => ty.fn_type(&params, false),
            None => self.context.void_type().fn_type(&params, false),
        };

        // Rust's wasm32 C ABI passes `TyrusString` indirectly, while LLVM
        // lowers the generated `{ptr, i64}` value as two scalar arguments.
        // Keep that target-specific convention at this one boundary: callers
        // use the ordinary generated-code signature and a private thunk spills
        // direct string arguments (and receives string results through sret)
        // in the runtime's `{ptr, u32, u32}` memory layout.
        let string_type = self.string_type();
        let has_string_parameter = params.iter().any(|parameter| {
            matches!(parameter, BasicMetadataTypeEnum::StructType(kind) if *kind == string_type)
        });
        let returns_string = return_type.is_some_and(
            |kind| matches!(kind, BasicTypeEnum::StructType(value) if value == string_type),
        );
        if self.target == CompileTarget::Wasm && (has_string_parameter || returns_string) {
            return self.declare_wasm_string_abi_thunk(
                name,
                function_type,
                params.as_slice(),
                return_type,
                string_type,
            );
        }

        if let Some(function) = self.module.get_function(name) {
            // The cache is keyed by name alone, so the *first* declaration of a
            // runtime function decides its signature and every later one is
            // discarded. Several functions are declared from more than one site,
            // and two sites that disagree used to mean the second was silently
            // ignored — the call would be emitted against the first spelling and
            // the mismatch would surface, if at all, as a corrupt argument.
            //
            // This is checked rather than trusted because the string
            // representation is migrating one call site at a time: marking one
            // declaration of `tyrus_crypto_jwt_decode_unverified` and forgetting
            // its twin is exactly the mistake this catches, and it is invisible
            // otherwise.
            debug_assert_eq!(
                function.get_type(),
                function_type,
                "`{name}` is declared with two different signatures; the first one wins and this \
                 call would be emitted against it"
            );
            return function;
        }

        let function = self.module.add_function(name, function_type, None);
        self.describe_allocator(name, function);
        self.describe_abort(name, function);
        self.describe_pure_runtime(name, function);
        function
    }

    /// Tells LLVM what the runtime's scalar helpers do to memory, so it can
    /// treat them as arithmetic rather than as opaque calls.
    ///
    /// The measurement that motivates this: a loop calling `sqrt(seed)` twice
    /// and `log(seed)` once on a *loop-invariant* argument kept all three calls
    /// inside the loop in a release build, three million times over. Neither
    /// common-subexpression elimination nor loop-invariant code motion could
    /// touch them, because a `declare` with no attributes might read or write
    /// anything, might not return, and might unwind — so LLVM has to assume it
    /// does all three.
    ///
    /// Cross-language LTO does not rescue this. It gives LLVM the Rust bodies,
    /// but these are `#[no_mangle] extern "C"` symbols the linker must keep,
    /// and the calls survived to the final assembly anyway. Saying it on the
    /// declaration is what makes the difference, the same way `describe_abort`
    /// says `noreturn` once for the function instead of leaving LLVM to infer
    /// it per call site.
    ///
    /// # What is deliberately *not* here
    ///
    /// `willreturn` is a promise, and a function that aborts the process breaks
    /// it. So the split below is not cosmetic: everything that can reach
    /// `tyrus_panic` on overflow — `factorial`, `permutation`, `combination`,
    /// `fibonacci` — and everything whose own integer arithmetic can trap under
    /// a debug runtime's overflow checks — `lcm` (`a / gcd * b`), `is_prime`
    /// and `next_prime` (`i * i`, `n + 1`) — gets `nounwind` and nothing more.
    /// `nounwind` stays true for them because an `extern "C"` function aborts
    /// rather than unwinding.
    ///
    /// `tyrus_math_random_range` is excluded outright: it reads and advances
    /// generator state, so it is neither pure nor repeatable, and describing it
    /// as pure would let LLVM collapse two draws into one.
    fn describe_pure_runtime(&self, name: &str, function: FunctionValue<'ctx>) {
        use inkwell::attributes::AttributeLoc;
        let enum_attribute = |key: &str, value: u64| {
            let id = inkwell::attributes::Attribute::get_named_enum_kind_id(key);
            debug_assert_ne!(id, 0, "`{key}` is not an attribute this LLVM knows");
            self.context.create_enum_attribute(id, value)
        };
        if is_pure_total_runtime_fn(name) {
            // `memory` carries a bitmask over the locations a function may
            // touch; zero is every location set to NoModRef, which prints as
            // `memory(none)`. It replaced the function-level `readnone`, which
            // this LLVM still knows as a *parameter* attribute and rejects on a
            // function — a rename that fails loudly at IR verification rather
            // than silently doing nothing, which is the good kind of change.
            function.add_attribute(AttributeLoc::Function, enum_attribute("memory", 0));
            for key in ["nounwind", "willreturn"] {
                function.add_attribute(AttributeLoc::Function, enum_attribute(key, 0));
            }
        } else if is_reading_total_runtime_fn(name) {
            // The same bitmask with every location set to Ref instead of
            // NoModRef: reads memory, writes none. That is enough for the
            // optimizer to fold two identical calls into one and to lift a call
            // whose arguments do not change out of a loop that writes nothing it
            // could read.
            //
            // The mask is two bits per location and this LLVM has six of them —
            // `argmem`, `inaccessiblemem`, `errnomem`, everything else, and two
            // target-specific ones. A mask sized to the locations one *expects*
            // silently claims the rest are untouched, which is a stronger
            // statement than intended: the three- and four-location versions of
            // this line printed `memory(argmem: read, inaccessiblemem: read,
            // errnomem: read)` and `memory(read, target_mem0: none,
            // target_mem1: none)`. Read the printed form back before believing
            // the encoding.
            //
            // Setting every location to Ref is the weakest thing that is true
            // here. These read only their arguments, so a tighter mask would
            // also hold, but the tighter one has to be re-audited the day a body
            // grows a lookup table and this one does not.
            const READS_EVERY_LOCATION: u64 = 0b01_01_01_01_01_01;
            function.add_attribute(
                AttributeLoc::Function,
                enum_attribute("memory", READS_EVERY_LOCATION),
            );
            for key in ["nounwind", "willreturn"] {
                function.add_attribute(AttributeLoc::Function, enum_attribute(key, 0));
            }
        } else if is_pure_aborting_runtime_fn(name) {
            function.add_attribute(AttributeLoc::Function, enum_attribute("nounwind", 0));
        }
    }

    /// Tells LLVM that the runtime's abort helpers never come back, and that
    /// the code reaching them is cold.
    ///
    /// All three are `-> !` on the Rust side, and the generated IR already puts
    /// an `unreachable` after each call — which is where LLVM was getting the
    /// information from, by inference, one call site at a time. Saying it on
    /// the declaration says it once, for the *function*: a branch into a `cold`
    /// callee is weighted against, so the safety check the compiler inserts
    /// around every arithmetic operation stops competing with the arithmetic
    /// for layout and registers.
    ///
    /// `nounwind` belongs here for the same reason it belongs on the
    /// allocator: these abort the process, they do not unwind, and a caller
    /// that believes otherwise keeps landing pads nothing will ever use.
    fn describe_abort(&self, name: &str, function: FunctionValue<'ctx>) {
        if !matches!(
            name,
            "tyrus_panic" | "tyrus_panic_user" | "tyrus_panic_validation"
        ) {
            return;
        }
        use inkwell::attributes::AttributeLoc;
        for key in ["noreturn", "cold", "nounwind"] {
            let id = inkwell::attributes::Attribute::get_named_enum_kind_id(key);
            function.add_attribute(
                AttributeLoc::Function,
                self.context.create_enum_attribute(id, 0),
            );
        }
    }

    fn declare_wasm_string_abi_thunk(
        &self,
        name: &str,
        generated_type: FunctionType<'ctx>,
        generated_params: &[BasicMetadataTypeEnum<'ctx>],
        generated_return: Option<BasicTypeEnum<'ctx>>,
        string_type: StructType<'ctx>,
    ) -> FunctionValue<'ctx> {
        let thunk_name = format!("__tyrus_wasm_string_abi_{name}");
        if let Some(thunk) = self.module.get_function(&thunk_name) {
            debug_assert_eq!(
                thunk.get_type(),
                generated_type,
                "`{name}` is declared with two different generated-code signatures"
            );
            return thunk;
        }

        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let i64_type = self.context.i64_type();
        let runtime_string_type = self
            .context
            .struct_type(&[pointer.into(), i32_type.into(), i32_type.into()], false);
        let is_string = |kind: BasicMetadataTypeEnum<'ctx>| matches!(kind, BasicMetadataTypeEnum::StructType(value) if value == string_type);

        let mut runtime_params = Vec::with_capacity(
            generated_params.len()
                + usize::from(generated_return.is_some_and(
                    |kind| matches!(kind, BasicTypeEnum::StructType(value) if value == string_type),
                )),
        );
        let returns_string = generated_return.is_some_and(
            |kind| matches!(kind, BasicTypeEnum::StructType(value) if value == string_type),
        );
        if returns_string {
            runtime_params.push(pointer.into());
        }
        runtime_params.extend(generated_params.iter().map(|kind| {
            if is_string(*kind) {
                BasicMetadataTypeEnum::PointerType(pointer)
            } else {
                *kind
            }
        }));
        let runtime_type = if returns_string {
            self.context.void_type().fn_type(&runtime_params, false)
        } else {
            match generated_return {
                Some(kind) => kind.fn_type(&runtime_params, false),
                None => self.context.void_type().fn_type(&runtime_params, false),
            }
        };
        let runtime = match self.module.get_function(name) {
            Some(function) => {
                debug_assert_eq!(
                    function.get_type(),
                    runtime_type,
                    "`{name}` is declared with two different runtime ABI signatures"
                );
                function
            }
            None => self.module.add_function(name, runtime_type, None),
        };

        let thunk = self.module.add_function(
            &thunk_name,
            generated_type,
            Some(inkwell::module::Linkage::Private),
        );
        let entry = self.context.append_basic_block(thunk, "entry");
        let builder = self.context.create_builder();
        builder.position_at_end(entry);

        let result_slot = returns_string.then(|| {
            builder
                .build_alloca(runtime_string_type, "string.result")
                .expect("the ABI thunk entry block accepts an alloca")
        });
        let mut arguments: Vec<BasicMetadataValueEnum<'ctx>> =
            Vec::with_capacity(runtime_params.len());
        if let Some(slot) = result_slot {
            arguments.push(slot.into());
        }
        for (index, kind) in generated_params.iter().enumerate() {
            let value = thunk
                .get_nth_param(index as u32)
                .expect("the ABI thunk has every declared parameter");
            if is_string(*kind) {
                let value = value.into_struct_value();
                let slot = builder
                    .build_alloca(runtime_string_type, "string.argument")
                    .expect("the ABI thunk entry block accepts an alloca");
                let data = builder
                    .build_extract_value(value, 0, "string.data")
                    .expect("a generated string has a data field");
                let packed = builder
                    .build_extract_value(value, 1, "string.lengths")
                    .expect("a generated string has packed lengths")
                    .into_int_value();
                let bytes = builder
                    .build_int_truncate(packed, i32_type, "string.bytes")
                    .expect("the byte length occupies the low word");
                let chars = builder
                    .build_right_shift(
                        packed,
                        i64_type.const_int(32, false),
                        false,
                        "string.chars.wide",
                    )
                    .and_then(|wide| builder.build_int_truncate(wide, i32_type, "string.chars"))
                    .expect("the character length occupies the high word");
                for (field, field_value) in
                    [data, bytes.into(), chars.into()].into_iter().enumerate()
                {
                    let address = builder
                        .build_struct_gep(runtime_string_type, slot, field as u32, "string.field")
                        .expect("the runtime string has three fields");
                    builder
                        .build_store(address, field_value)
                        .expect("the ABI thunk can initialize a string field");
                }
                arguments.push(slot.into());
            } else {
                arguments.push(value.into());
            }
        }

        let call = builder
            .build_call(runtime, &arguments, "runtime.call")
            .expect("the marshalled runtime call has the declared signature");
        if let Some(slot) = result_slot {
            let data = builder
                .build_load(
                    pointer,
                    builder
                        .build_struct_gep(runtime_string_type, slot, 0, "result.data.addr")
                        .expect("data field exists"),
                    "result.data",
                )
                .expect("the runtime initialized the string result")
                .into_pointer_value();
            let bytes = builder
                .build_load(
                    i32_type,
                    builder
                        .build_struct_gep(runtime_string_type, slot, 1, "result.bytes.addr")
                        .expect("byte field exists"),
                    "result.bytes",
                )
                .expect("the runtime initialized the byte length")
                .into_int_value();
            let chars = builder
                .build_load(
                    i32_type,
                    builder
                        .build_struct_gep(runtime_string_type, slot, 2, "result.chars.addr")
                        .expect("character field exists"),
                    "result.chars",
                )
                .expect("the runtime initialized the character length")
                .into_int_value();
            let bytes = builder
                .build_int_z_extend(bytes, i64_type, "result.bytes.wide")
                .expect("the packed word is i64");
            let chars = builder
                .build_int_z_extend(chars, i64_type, "result.chars.wide")
                .and_then(|wide| {
                    builder.build_left_shift(
                        wide,
                        i64_type.const_int(32, false),
                        "result.chars.packed",
                    )
                })
                .expect("the character length occupies the high word");
            let packed = builder
                .build_or(bytes, chars, "result.lengths")
                .expect("the two lengths form one packed word");
            let value = builder
                .build_insert_value(string_type.get_undef(), data, 0, "result.string")
                .and_then(|value| builder.build_insert_value(value, packed, 1, "result.string"))
                .expect("the generated string has two fields");
            builder
                .build_return(Some(&value))
                .expect("the ABI thunk returns the generated string");
        } else if let Some(value) = call.try_as_basic_value().basic() {
            builder
                .build_return(Some(&value))
                .expect("the ABI thunk forwards the runtime result");
        } else {
            builder
                .build_return(None)
                .expect("the ABI thunk forwards a void runtime call");
        }
        thunk
    }

    /// Tells LLVM that the string allocator is an allocator, and that the
    /// release is its matching free.
    ///
    /// Emitting `malloc` directly used to give this away for free: LLVM knows
    /// that function by name, so it could delete an allocation whose result is
    /// never read and pair it with the `free` that followed. Routing both
    /// through the runtime — which the reference count required, so the layout
    /// of a buffer has one definition — turned them into opaque calls, and the
    /// optimizer stopped being able to say anything about them. A loop whose
    /// concatenation is dead went from 5,2 ms to 38,4 ms on that alone.
    ///
    /// These attributes give the information back. `allockind`/`alloc-family`
    /// let LLVM pair the two, `allocsize` says the first argument is the size,
    /// and `noalias` on the result is what makes a fresh buffer analysable at
    /// all. Nothing here changes what the functions do; it describes what they
    /// already did in terms the optimizer can act on.
    fn describe_allocator(&self, name: &str, function: FunctionValue<'ctx>) {
        use inkwell::attributes::AttributeLoc;
        let string_attribute =
            |key: &str, value: &str| self.context.create_string_attribute(key, value);
        let enum_attribute = |key: &str| {
            let id = inkwell::attributes::Attribute::get_named_enum_kind_id(key);
            self.context.create_enum_attribute(id, 0)
        };
        match name {
            "tyrus_string_alloc" => {
                function.add_attribute(
                    AttributeLoc::Function,
                    string_attribute("alloc-family", "tyrus_string"),
                );
                function.add_attribute(
                    AttributeLoc::Function,
                    string_attribute("allockind", "alloc,uninitialized"),
                );
                function.add_attribute(
                    AttributeLoc::Function,
                    self.context.create_enum_attribute(
                        inkwell::attributes::Attribute::get_named_enum_kind_id("allocsize"),
                        // One operand, encoded as LLVM stores it: the size
                        // argument's index in the high half, no element count.
                        0xffff_ffff,
                    ),
                );
                function.add_attribute(AttributeLoc::Return, enum_attribute("noalias"));
                function.add_attribute(AttributeLoc::Function, enum_attribute("nounwind"));
                function.add_attribute(AttributeLoc::Function, enum_attribute("willreturn"));
            }
            "tyrus_string_release_buffer" => {
                function.add_attribute(
                    AttributeLoc::Function,
                    string_attribute("alloc-family", "tyrus_string"),
                );
                function.add_attribute(
                    AttributeLoc::Function,
                    string_attribute("allockind", "free"),
                );
                function.add_attribute(AttributeLoc::Function, enum_attribute("nounwind"));
                function.add_attribute(AttributeLoc::Function, enum_attribute("willreturn"));
            }
            _ => {}
        }
    }

    // ── Entry point ───────────────────────────────────────────────────────────

    /// Common codegen pipeline: normalize, resolve, forward-declare, emit,
    /// verify. Returns the verified module. Used by both file-based and JIT
    /// compilation.
    pub(crate) fn codegen_and_verify(self, program: &Program) -> Result<Module<'ctx>, String> {
        self.codegen_and_verify_with_repl_cleanup(program, None, &[])
    }

    pub(crate) fn codegen_and_verify_with_repl_cleanup(
        mut self,
        program: &Program,
        cleanup_name: Option<&str>,
        cleanup_globals: &[String],
    ) -> Result<Module<'ctx>, String> {
        // On wasm32, pre-declare libc allocator functions with the correct
        // `size_t` (i32) signature before any other code has a chance to
        // declare them with a hard-coded i64_type. On native, the default
        // i64_type matches x86_64's size_t, so no pre-declaration is needed.
        if self.target == CompileTarget::Wasm {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let size_param = self.usize_type().into();
            self.declare_libc_fn("malloc", &[size_param], Some(pointer.into()));
            self.declare_libc_fn(
                "realloc",
                &[pointer.into(), size_param],
                Some(pointer.into()),
            );
            self.declare_libc_fn("free", &[pointer.into()], None);
        }
        // Resolve generic applications and `keyof` in every annotation up front,
        // matching the type checker, so the backend only sees concrete types.
        let mut program = program.clone();
        tyrus_core::type_resolve::normalize_program(&mut program);
        // Native modules can export behavior interfaces just like source
        // modules. Materialize an imported behavior in this program so its
        // body reaches the same extension-method registration and emission
        // path as a locally declared `interface Methods at T`.
        let native_behavior_items = program
            .imports
            .iter()
            .flat_map(|import| {
                import.specifiers.iter().filter_map(move |specifier| {
                    let behavior = tyrus_core::module_loader::native_export_behavior(
                        &import.source,
                        &specifier.imported,
                    )?;
                    Some(Item::BehaviorInterfaceDecl {
                        name: specifier.local.clone(),
                        type_params: Vec::new(),
                        targets: behavior.targets,
                        extends: behavior.extends,
                        methods: behavior.methods,
                        bindings: behavior.bindings,
                        span: tyrus_core::span::Span::DUMMY,
                    })
                })
            })
            .collect::<Vec<_>>();
        program.items.extend(native_behavior_items);
        tyrus_core::validators::resolve_membership_decorator_constants(
            &mut program,
            &std::collections::HashMap::new(),
        );
        let program = &program;
        // Asked once for the whole program, before anything is emitted: the
        // question is about a declaration's whole function, which the
        // statement-at-a-time emitter below never sees.
        self.contained_arrays = tyrus_core::escape_analysis::analyze(program);
        self.constant_global_arrays =
            tyrus_core::escape_analysis::analyze_constant_global_arrays(program);
        self.checked_indexes = tyrus_core::bounds_check::analyze(program);
        self.confined_closures = tyrus_core::escape_analysis::analyze_confined_closures(program);
        for item in &program.items {
            if let Item::BehaviorInterfaceDecl { name, targets, .. } = item {
                self.behavior_targets.insert(name.clone(), targets.clone());
            }
        }
        for _ in 0..program.items.len() {
            let mut changed = false;
            for item in &program.items {
                let Item::BehaviorInterfaceDecl { name, extends, .. } = item else {
                    continue;
                };
                let inherited = extends
                    .iter()
                    .filter_map(|supertype| {
                        let Type::Named(super_name) = supertype else {
                            return None;
                        };
                        self.behavior_targets.get(super_name).cloned()
                    })
                    .flatten()
                    .collect::<Vec<_>>();
                let entry = self.behavior_targets.entry(name.clone()).or_default();
                for target in inherited {
                    if !entry.contains(&target) {
                        entry.push(target);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        for item in &program.items {
            let Item::BehaviorInterfaceDecl {
                name,
                targets,
                methods,
                ..
            } = item
            else {
                continue;
            };
            let effective_targets = self
                .behavior_targets
                .get(name)
                .cloned()
                .unwrap_or_else(|| targets.clone());
            for (target_index, target) in effective_targets.iter().enumerate() {
                for method in methods {
                    if !method.type_params.is_empty() {
                        return Err(format!(
                            "error: generic extension method `{}` is not supported yet",
                            method.name
                        ));
                    }
                    if matches!(method.ret_type, Type::Infer) {
                        return Err(format!(
                            "error: extension method `{}` must declare a return type",
                            method.name
                        ));
                    }
                    let symbol = format!("__tyrus_at_{}_{}_{}", name, method.name, target_index);
                    if let Some(existing) = self
                        .extension_methods
                        .iter()
                        .find(|existing| existing.target == *target && existing.name == method.name)
                    {
                        return Err(format!(
                            "error[E0034]: multiple extension methods named `{}` apply to `{target}` through `{}` and `{name}`",
                            method.name, existing.owner
                        ));
                    }
                    self.extension_methods.push(ExtensionMethod {
                        owner: name.clone(),
                        target: target.clone(),
                        name: method.name.clone(),
                        symbol: symbol.clone(),
                    });
                }
                if let Item::BehaviorInterfaceDecl { bindings, .. } = item {
                    for binding in bindings {
                        // A binding is one string doing two jobs: the symbol to
                        // call, and the method name written at the call site
                        // (`value.ownerText()`). The module loader renames the
                        // symbol, so outside the entry file the two diverge —
                        // registering the renamed symbol as the method name
                        // made every call through a module-declared binding
                        // fail to resolve.
                        let method_name = tyrus_core::module_loader::original_global_name(binding);
                        if let Some(existing) = self.extension_methods.iter().find(|existing| {
                            existing.target == *target && existing.name == method_name
                        }) {
                            return Err(format!(
                                "error[E0034]: multiple extension methods named `{method_name}` apply to `{target}` through `{}` and `{name}`",
                                existing.owner
                            ));
                        }
                        self.extension_methods.push(ExtensionMethod {
                            owner: name.clone(),
                            target: target.clone(),
                            name: method_name.to_string(),
                            symbol: binding.clone(),
                        });
                    }
                }
            }
        }
        // `assertThrows` generates a `catch` for the type its argument
        // declares, so the declared effects have to be known before any body
        // is emitted.
        for item in &program.items {
            if let Item::FnDecl { name, throws, .. } = item {
                if !throws.is_empty() {
                    self.fn_throws.insert(name.clone(), throws.clone());
                }
            }
        }
        for item in &program.items {
            if let Item::FnDecl {
                name, params, body, ..
            } = item
            {
                match returns_owned_container_analysis(
                    params,
                    body,
                    &self.fn_owned_returns,
                    &self.fn_conditionally_owned_returns,
                ) {
                    Some(bits)
                        if !bits.is_empty()
                            && bits.iter().all(|b| *b == ReturnOwnership::Owned) =>
                    {
                        self.fn_owned_returns.insert(name.clone());
                    }
                    Some(bits)
                        if bits.iter().any(|b| {
                            matches!(b, ReturnOwnership::Owned | ReturnOwnership::Forwarded)
                        }) =>
                    {
                        // Some paths allocate or forward another conditionally-
                        // owned call's result, some hand back a parameter — the
                        // shape the all-or-nothing check above leaves leaking.
                        // The caller cannot know which ran; the callee does, so
                        // it tells the caller through the `tyrus.return.owned`
                        // TLS bit, written at each `return` and read back right
                        // after the call. A `Forwarded` return re-reads the bit
                        // the inner call already set rather than writing a
                        // fresh constant — see `emit_conditional_return_owned_bit`.
                        self.fn_conditionally_owned_returns.insert(name.clone());
                    }
                    _ => {}
                }
            }
        }
        validate_async_codegen_support(program)?;
        // Generic definitions used to merge interface inheritance consistently
        // with the type checker.
        let generic_defs = tyrus_core::type_resolve::GenericDefs::collect(program);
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
                self.register_interface(name.clone(), merged);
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
                    self.register_interface(name.clone(), merged_fields.clone());
                } else if let Type::Union(variants) = ty {
                    let fields = merged_union_fields(variants);
                    if !fields.is_empty() {
                        self.register_interface(name.clone(), fields);
                    }
                }
            }
        }
        for item in &program.items {
            let Item::BehaviorInterfaceDecl {
                name,
                targets: _,
                methods,
                ..
            } = item
            else {
                continue;
            };
            let effective_targets = self.behavior_targets.get(name).cloned().unwrap_or_default();
            for (target_index, target) in effective_targets.iter().enumerate() {
                for method in methods {
                    let symbol = format!("__tyrus_at_{}_{}_{}", name, method.name, target_index);
                    let params = specialize_extension_receiver(&method.params, target);
                    self.forward_declare_fn(&symbol, &params, &method.ret_type);
                }
            }
        }
        // Register imported native namespace values so expr_type_hint can
        // resolve their types for method dispatch (e.g., digest.sha256()).
        for import in &program.imports {
            if import.source == "tyrus:crypto" {
                for spec in &import.specifiers {
                    if let Some((ty, _, _)) = tyrus_core::module_loader::native_export_info(
                        &import.source,
                        &spec.imported,
                    ) {
                        // Create a dummy global to hold the namespace value.
                        let llvm_ty = self.llvm_type(&ty);
                        let global = self.module.add_global(
                            llvm_ty,
                            None,
                            &format!("__tyrus_ns_{}", spec.local),
                        );
                        global.set_initializer(&llvm_ty.const_zero());
                        self.store_var(&spec.local, global.as_pointer_value(), ty);
                    }
                }
            }
        }
        for name in tyrus_core::module_loader::math_constant_names() {
            if let Some(value) = tyrus_core::module_loader::math_constant_value(name) {
                let target = format!("__tyrus_math_{}", name);
                let ty = Type::F64;
                let llvm_ty = self.llvm_type(&ty);
                let float_ty = llvm_ty.into_float_type();
                let global = self.module.add_global(float_ty, None, &target);
                global.set_initializer(&float_ty.const_float(value));
                self.store_var(&target, global.as_pointer_value(), ty);
            }
        }
        // Forward-declare functions and module-level storage so references do
        // not depend on declaration order.
        for item in &program.items {
            if let Item::FnDecl {
                name,
                is_async: true,
                ..
            } = item
            {
                self.async_functions.insert(name.clone());
            }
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
                    is_async,
                    params,
                    ret_type,
                    body,
                    ..
                } = item
                else {
                    continue;
                };
                let resolved = if *is_async {
                    self.resolved_async_fn_ret_type(name, params, ret_type, body)
                } else {
                    self.resolved_fn_ret_type(name, params, ret_type, body)
                };
                match resolved {
                    Ok(ret_type) if *is_async && name == "main" => {
                        self.forward_declare_async_main(name, params, &ret_type)
                    }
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

        // A declaration-only entry file still represents a valid executable
        // program. Emit the synthetic no-op entry point so the native linker
        // always receives a `main` symbol.
        if self.module.get_function("main").is_none() {
            self.ensure_main_block()?;
        }
        self.finish_main();

        if let Some(cleanup_name) = cleanup_name {
            self.emit_repl_cleanup(cleanup_name, cleanup_globals)?;
        }

        self.module.verify().map_err(|error| {
            if std::env::var("TYRUS_DUMP_IR").is_ok() {
                eprintln!("{}", self.module.print_to_string().to_string());
            }
            format!("invalid LLVM IR: {error}")
        })?;

        Ok(self.module)
    }

    pub(crate) fn emit_repl_cleanup(
        &mut self,
        cleanup_name: &str,
        globals: &[String],
    ) -> Result<(), String> {
        let function_type = self.context.void_type().fn_type(&[], false);
        let function = self.module.add_function(cleanup_name, function_type, None);
        let entry = self.context.append_basic_block(function, "entry");
        let previous_block = self.builder.get_insert_block();
        self.builder.position_at_end(entry);
        self.emit_owned_native_cleanups_for_names(0, globals);
        self.builder.build_return(None).unwrap();
        if let Some(previous_block) = previous_block {
            self.builder.position_at_end(previous_block);
        }
        Ok(())
    }

    pub fn compile(self, program: &Program, output: &str) -> Result<(), String> {
        let module = self.codegen_and_verify(program)?;

        // Emit LLVM IR to file
        let ll_path = format!("{output}.ll");
        module
            .print_to_file(Path::new(&ll_path))
            .map_err(|e| format!("error writing IR: {e}"))?;

        Ok(())
    }

    /// Codegen then JIT-compile and run in-process. Returns captured stdout.
    /// Uses the runtime library symbols available in the host process.
    pub fn jit_and_run(self, program: &Program) -> Result<String, String> {
        let module = self.codegen_and_verify(program)?;

        // Run mem2reg (promote alloca to SSA registers) and instcombine before
        // passing to MCJIT. Without these passes, MCJIT crashed with SIGSEGV on
        // functions that use local variables (alloca) or have cross-function
        // calls within the same module. That was observed on LLVM 17 and has
        // not been re-tested since the move to 22 — the passes stay because
        // they are cheap and the failure they avoided was a hard crash, not
        // because the crash is known to still be there.
        Self::optimize_module(&module);

        use inkwell::OptimizationLevel;

        let engine = module
            .create_jit_execution_engine(OptimizationLevel::None)
            .map_err(|e| {
                let msg = e.to_str().unwrap_or("unknown JIT error");
                format!("error[jit]: {msg}")
            })?;

        engine.run_static_constructors();

        for item in &program.items {
            if let Item::FnDecl { name, .. } = item {
                let _ = engine.get_function_address(name);
            }
        }

        let main_addr = engine
            .get_function_address("main")
            .map_err(|_| "error[jit]: main not found".to_string())?;

        let result = capture_stdout(|| unsafe {
            let main_fn: unsafe extern "C" fn() -> i32 =
                std::mem::transmute::<usize, unsafe extern "C" fn() -> i32>(main_addr);
            main_fn();
        })?;

        Ok(result)
    }

    /// Run optimization passes on the module to enable MCJIT compatibility.
    ///
    /// MCJIT crashed with SIGSEGV on unoptimized IR that uses alloca (local
    /// variables) or cross-function calls; `mem2reg` eliminates the allocas and
    /// `instcombine` simplifies what is left before the JIT sees it. Measured
    /// on LLVM 17 and not re-verified on 22.
    pub(crate) fn optimize_module(module: &Module<'_>) {
        let target_triple = TargetMachine::get_default_triple();
        if let Ok(target) = Target::from_triple(&target_triple) {
            if let Some(target_machine) = target.create_target_machine(
                &target_triple,
                "",
                "",
                inkwell::OptimizationLevel::None,
                RelocMode::Default,
                CodeModel::Default,
            ) {
                let opts = PassBuilderOptions::create();
                // `no-verify-fixpoint` disables a check LLVM 22 added to
                // InstCombine, which aborts the process when a single run does
                // not converge in one iteration. It verifies InstCombine's own
                // convergence, not the validity of what it is given: this IR
                // has already passed the LLVM verifier in
                // `codegen_and_verify`, and the default pipeline reaches a
                // fixpoint by iterating the pass, which a two-pass pipeline
                // like this one has no way to do. LLVM's own error message
                // names this flag as the remedy.
                //
                // Left as a hard `LLVM ERROR`, it took down the whole REPL
                // process — not the evaluation — on a second array declaration.
                let _ = module.run_passes(
                    "mem2reg,instcombine<no-verify-fixpoint>",
                    &target_machine,
                    opts,
                );
            }
        }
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

    fn resolved_async_fn_ret_type(
        &self,
        name: &str,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
    ) -> Result<Type, String> {
        let inferred = self.resolved_fn_ret_type(name, params, ret_type, body)?;
        if promise_payload_type(&inferred).is_some() {
            Ok(inferred)
        } else {
            Ok(Type::Apply {
                name: "Promise".to_string(),
                args: vec![inferred],
            })
        }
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
            "{name}.__tyrus_generic.{}",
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
        let previous_owned_closures =
            std::mem::replace(&mut self.owned_closure_vars, vec![HashSet::new()]);
        let previous_owned_closure_drops =
            std::mem::replace(&mut self.owned_closure_drop_fns, vec![HashMap::new()]);
        let previous_owned_native =
            std::mem::replace(&mut self.owned_native_vars, vec![HashMap::new()]);
        let previous_native_results = std::mem::take(&mut self.pending_owned_native_results);
        // A `for...of` in the *caller* must not be released from inside this
        // body: its array is a value in another LLVM function, and emitting
        // that release here is a cross-function reference — invalid IR, the
        // same reason every stack above is swapped.
        let previous_for_of_iterables = std::mem::take(&mut self.for_of_iterable_cleanups);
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
        self.owned_closure_vars = previous_owned_closures;
        self.owned_closure_drop_fns = previous_owned_closure_drops;
        self.owned_native_vars = previous_owned_native;
        self.pending_owned_native_results = previous_native_results;
        self.for_of_iterable_cleanups = previous_for_of_iterables;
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
            Item::BehaviorInterfaceDecl { name, methods, .. } => {
                let effective_targets =
                    self.behavior_targets.get(name).cloned().unwrap_or_default();
                for (target_index, target) in effective_targets.iter().enumerate() {
                    for method in methods {
                        let synthetic = Item::FnDecl {
                            name: format!("__tyrus_at_{}_{}_{}", name, method.name, target_index),
                            is_async: false,
                            is_comptime: false,
                            type_params: method.type_params.clone(),
                            params: specialize_extension_receiver(&method.params, target),
                            ret_type: method.ret_type.clone(),
                            throws: method.throws.clone(),
                            body: method.body.clone(),
                            span: method.span,
                        };
                        self.emit_item(&synthetic)?;
                    }
                }
                Ok(())
            }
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
                    let ret_type = self.resolved_async_fn_ret_type(name, params, ret_type, body)?;
                    return self.emit_async_function(name, params, &ret_type, body);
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

                if !self.current_block_terminated() {
                    self.emit_owned_closure_cleanups(None)?;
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

                self.pending_owned_native_results.clear();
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

    /// The suspension of a loop condition that awaits inside a larger expression,
    /// with the payload type the condition reads back. Restricted to Copy payloads:
    /// the value is consumed by the condition on every iteration and has no owner to
    /// release it.
    /// The `i1` a resumed loop condition tests. When the `await` was nested inside a
    /// larger condition, the payload goes into a slot the re-emitted condition reads
    /// through the `await` it replaces.
    fn emit_async_loop_condition(
        &mut self,
        condition: Option<&AsyncConditionExpr>,
        value: BasicValueEnum<'ctx>,
    ) -> Result<inkwell::values::IntValue<'ctx>, String> {
        let Some(condition) = condition else {
            return Ok(value.into_int_value());
        };
        let slot = self
            .builder
            .build_alloca(
                self.llvm_type(&condition.payload),
                "async.condition.payload",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(slot, value)
            .map_err(|error| error.to_string())?;
        self.async_await_values
            .last_mut()
            .ok_or_else(|| "internal: async condition emitted outside an async frame".to_string())?
            .insert(condition.span, (slot, condition.payload.clone()));
        let tested = self.emit_expr(&condition.expression);
        if let Some(values) = self.async_await_values.last_mut() {
            values.remove(&condition.span);
        }
        Ok(tested?.into_int_value())
    }

    fn async_nested_condition(
        &mut self,
        cond: &Expr,
        outer_index: usize,
    ) -> Option<(Expr, AsyncConditionExpr)> {
        let (continuation, awaited, guard) =
            if let Some((guard, continuation, awaited)) = guarded_nested_condition_await(cond) {
                (continuation, awaited, Some(guard.clone()))
            } else {
                (cond, nested_condition_await(cond)?, None)
            };
        let ExprKind::Await(dependency) = awaited.kind() else {
            return None;
        };
        let promise = self.expr_type_hint(dependency)?;
        let payload = promise_payload_type(transparent_codegen_type(&promise))?;
        let payload = self.resolve_type(payload);
        if !payload.is_copy() {
            return None;
        }
        // The re-emitted condition reads its payload from a slot keyed by the span of
        // the `await` it replaces, so that span has to identify one node and no other.
        // Source spans do not always: a program parsed without token ranges carries
        // `Span::DUMMY` everywhere, and every node would answer to the same key. The
        // copy therefore gets synthetic ids, exactly as a continuation template does.
        let mut expression = continuation.clone();
        let mut id = 0usize;
        assign_async_expression_ids(&mut expression, outer_index, &mut id);
        let mut awaits = Vec::new();
        collect_await_expressions(&expression, &mut awaits);
        let span = awaits.first()?.span;
        Some((
            dependency.as_ref().clone(),
            AsyncConditionExpr {
                expression,
                span,
                payload,
                guard,
            },
        ))
    }

    fn async_expression_await_sites(
        &mut self,
        statement: &Stmt,
        outer_index: usize,
    ) -> Vec<AsyncAwaitSite> {
        let mut continuation_statement = statement.clone();
        {
            let Some(expression) =
                simple_async_statement_expression_mut(&mut continuation_statement)
            else {
                return Vec::new();
            };
            let mut expression_id = 0usize;
            assign_async_expression_ids(expression, outer_index, &mut expression_id);
        }
        let continuation_template = continuation_statement.clone();
        let expression = simple_async_statement_expression(&continuation_statement).unwrap();
        let mut awaited = Vec::new();
        collect_await_expressions(expression, &mut awaited);
        let awaited_count = awaited.len();
        awaited
            .into_iter()
            .enumerate()
            .filter_map(|(index, awaited)| {
                let ExprKind::Await(dependency) = awaited.kind() else {
                    return None;
                };
                let promise_type = self.expr_type_hint(dependency)?;
                let payload = promise_payload_type(transparent_codegen_type(&promise_type))?;
                let payload = self.resolve_type(payload);
                let mut prefix_expressions = Vec::new();
                collect_prefixes_before_await(expression, awaited.span, &mut prefix_expressions);
                let prefixes = prefix_expressions
                    .into_iter()
                    .filter(|prefix| async_prefix_requires_storage(prefix))
                    .map(|prefix| {
                        let ty = self
                            .expr_type_hint(prefix)
                            .map(|ty| self.resolve_type(&ty))?;
                        ty.is_copy().then(|| (prefix.clone(), ty))
                    })
                    .collect::<Option<Vec<_>>>()?;
                let guard = (awaited_count == 1)
                    .then(|| conditional_guard_for_await(expression, awaited.span))
                    .flatten();
                (payload.is_copy() || self.async_owned_value_supported(&payload)).then(|| {
                    AsyncAwaitSite {
                        outer_index,
                        dependency: dependency.as_ref().clone(),
                        kind: AsyncAwaitKind::Expression {
                            statement: continuation_template.clone(),
                            span: awaited.span,
                            ty: payload,
                            prefixes,
                            guard,
                            final_in_statement: index + 1 == awaited_count,
                        },
                    }
                })
            })
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn async_if_branch_await_site(
        &self,
        _statement: &Stmt,
        outer_index: usize,
        cond: &Expr,
        then_block: &[Stmt],
        else_block: Option<&[Stmt]>,
        try_context: Option<AsyncTryContext>,
        control_context: Option<AsyncControlContext>,
    ) -> Vec<AsyncAwaitSite> {
        if first_await_expression(cond).is_some() {
            return Vec::new();
        }
        let Some(then_awaits) = direct_awaits_in_block(then_block) else {
            return Vec::new();
        };
        let else_body = else_block.unwrap_or_default();
        let Some(else_awaits) = direct_awaits_in_block(else_body) else {
            return Vec::new();
        };
        if then_awaits.is_empty() == else_awaits.is_empty() {
            return Vec::new();
        }
        let (await_in_then, sites, selected, other) = if then_awaits.is_empty() {
            (false, else_awaits, else_body, then_block)
        } else {
            (true, then_awaits, then_block, else_body)
        };
        sites
            .iter()
            .enumerate()
            .map(|(site_index, (await_index, dependency, action))| {
                let start = site_index
                    .checked_sub(1)
                    .map(|previous| sites[previous].0 + 1)
                    .unwrap_or(0);
                let final_in_branch = site_index + 1 == sites.len();
                AsyncAwaitSite {
                    outer_index,
                    dependency: dependency.clone(),
                    kind: AsyncAwaitKind::IfBranch {
                        cond: cond.clone(),
                        before: selected[start..*await_index].to_vec(),
                        after: final_in_branch
                            .then(|| selected[await_index + 1..].to_vec())
                            .unwrap_or_default(),
                        other: other.to_vec(),
                        await_in_then,
                        action: action.clone(),
                        first_in_branch: site_index == 0,
                        final_in_branch,
                        try_context: try_context.clone(),
                        control_context: control_context.clone(),
                    },
                }
            })
            .collect()
    }

    fn async_if_in_control_body_await_sites(
        &self,
        outer_index: usize,
        body: &[Stmt],
        context: AsyncControlContext,
    ) -> Vec<AsyncAwaitSite> {
        let mut selected = None;
        for (index, statement) in body.iter().enumerate() {
            if first_await_in_block(std::slice::from_ref(statement)).is_none() {
                continue;
            }
            if selected.is_some() {
                return Vec::new();
            }
            let StmtKind::Expr(expression) = statement.kind() else {
                return Vec::new();
            };
            let ExprKind::If {
                cond,
                then_block,
                else_block,
            } = expression.kind()
            else {
                return Vec::new();
            };
            if first_await_expression(cond).is_some() {
                return Vec::new();
            }
            selected = Some((index, statement, cond, then_block, else_block.as_deref()));
        }
        let Some((index, statement, cond, then_block, else_block)) = selected else {
            return Vec::new();
        };
        self.async_if_branch_await_site(
            statement,
            outer_index,
            cond,
            then_block,
            else_block,
            None,
            Some(context.with_surrounding(body[..index].to_vec(), body[index + 1..].to_vec())),
        )
    }

    fn async_recursive_control_await_sites(
        &mut self,
        outer_index: usize,
        statement: &Stmt,
    ) -> Vec<AsyncAwaitSite> {
        let mut contexts = Vec::new();
        self.async_descend_control_statement(outer_index, statement, &mut contexts)
            .unwrap_or_default()
    }

    fn async_descend_control_block(
        &mut self,
        outer_index: usize,
        body: &[Stmt],
        contexts: &mut Vec<AsyncControlContext>,
    ) -> Option<Vec<AsyncAwaitSite>> {
        if let Some(sites) = direct_awaits_in_block(body).filter(|sites| !sites.is_empty()) {
            return Some(
                sites
                    .iter()
                    .enumerate()
                    .map(|(site_index, (await_index, dependency, action))| {
                        let start = site_index
                            .checked_sub(1)
                            .map(|previous| sites[previous].0 + 1)
                            .unwrap_or(0);
                        let final_in_path = site_index + 1 == sites.len();
                        AsyncAwaitSite {
                            outer_index,
                            dependency: dependency.clone(),
                            kind: AsyncAwaitKind::ControlFlow {
                                contexts: contexts.clone(),
                                before: body[start..*await_index].to_vec(),
                                after: final_in_path
                                    .then(|| body[await_index + 1..].to_vec())
                                    .unwrap_or_default(),
                                action: action.clone(),
                                enter_depth: if site_index == 0 { 0 } else { contexts.len() },
                                exit_depth: if final_in_path { 0 } else { contexts.len() },
                            },
                        }
                    })
                    .collect(),
            );
        }
        let nested = body
            .iter()
            .enumerate()
            .filter(|(_, statement)| {
                first_await_in_block(std::slice::from_ref(*statement)).is_some()
            })
            .collect::<Vec<_>>();
        if nested.is_empty() {
            return None;
        }
        let mut paths = Vec::new();
        for (path_index, (index, statement)) in nested.iter().enumerate() {
            let previous = path_index
                .checked_sub(1)
                .map(|previous| nested[previous].0 + 1)
                .unwrap_or(0);
            let next = nested
                .get(path_index + 1)
                .map(|(index, _)| *index)
                .unwrap_or(body.len());
            contexts.push(AsyncControlContext::Block {
                before: body[previous..*index].to_vec(),
                after: body[index + 1..next].to_vec(),
            });
            paths.extend(self.async_descend_control_statement(outer_index, statement, contexts)?);
            contexts.pop();
        }
        for site_index in 0..paths.len() {
            let previous_contexts = site_index
                .checked_sub(1)
                .and_then(|previous| control_flow_contexts(&paths[previous]))
                .map(<[AsyncControlContext]>::to_vec);
            let next_contexts = paths
                .get(site_index + 1)
                .and_then(control_flow_contexts)
                .map(<[AsyncControlContext]>::to_vec);
            let (contexts, enter_depth, exit_depth) =
                control_flow_contexts_mut(&mut paths[site_index])?;
            *enter_depth = previous_contexts
                .as_deref()
                .map(|previous| common_control_context_prefix(previous, contexts))
                .unwrap_or(0);
            *exit_depth = next_contexts
                .as_deref()
                .map(|next| common_control_context_prefix(contexts, next))
                .unwrap_or(0);
        }
        Some(paths)
    }

    fn async_descend_control_statement(
        &mut self,
        outer_index: usize,
        statement: &Stmt,
        contexts: &mut Vec<AsyncControlContext>,
    ) -> Option<Vec<AsyncAwaitSite>> {
        if let Some([(await_index, dependency, action)]) =
            direct_awaits_in_block(std::slice::from_ref(statement)).as_deref()
        {
            debug_assert_eq!(*await_index, 0);
            return Some(vec![AsyncAwaitSite {
                outer_index,
                dependency: dependency.clone(),
                kind: AsyncAwaitKind::ControlFlow {
                    contexts: contexts.clone(),
                    before: Vec::new(),
                    after: Vec::new(),
                    action: action.clone(),
                    enter_depth: 0,
                    exit_depth: 0,
                },
            }]);
        }
        if let StmtKind::Switch {
            expr,
            cases,
            default,
            default_index,
        } = statement.kind()
        {
            let sites = self.async_switch_await_sites(
                outer_index,
                expr,
                cases,
                default,
                *default_index,
                Some(AsyncSwitchContext::Recursive {
                    contexts: contexts.clone(),
                    enter_depth: 0,
                    exit_depth: 0,
                }),
            );
            return (!sites.is_empty()).then_some(sites);
        }
        if let StmtKind::TryCatch {
            try_body,
            catch_binding,
            catch_type,
            catch_type_span: _,
            catch_body,
            finally_body: Some(finally_body),
        } = statement.kind()
        {
            if first_await_in_block(try_body).is_none()
                && first_await_in_block(catch_body).is_none()
            {
                if let Some(finally_sites) =
                    direct_awaits_in_block(finally_body).filter(|sites| !sites.is_empty())
                {
                    let return_storage = self
                        .return_types
                        .last()
                        .filter(|ty| !matches!(transparent_codegen_type(ty), Type::Void))
                        .map(|_| format!("__tyrus_async_finally_return_{outer_index}"));
                    return Some(
                        finally_sites
                            .iter()
                            .enumerate()
                            .map(|(site_index, (await_index, dependency, action))| {
                                let start = site_index
                                    .checked_sub(1)
                                    .map(|previous| finally_sites[previous].0 + 1)
                                    .unwrap_or(0);
                                let final_in_finally = site_index + 1 == finally_sites.len();
                                AsyncAwaitSite {
                                    outer_index,
                                    dependency: dependency.clone(),
                                    kind: AsyncAwaitKind::FinallyCompletion {
                                        contexts: contexts.clone(),
                                        enter_depth: if site_index == 0 {
                                            0
                                        } else {
                                            contexts.len()
                                        },
                                        exit_depth: if final_in_finally {
                                            0
                                        } else {
                                            contexts.len()
                                        },
                                        try_body: try_body.clone(),
                                        catch_binding: catch_binding.clone(),
                                        catch_type: catch_type.clone(),
                                        catch_body: catch_body.clone(),
                                        before: finally_body[start..*await_index].to_vec(),
                                        after: final_in_finally
                                            .then(|| finally_body[await_index + 1..].to_vec())
                                            .unwrap_or_default(),
                                        action: action.clone(),
                                        mode_storage: format!(
                                            "__tyrus_async_finally_mode_{outer_index}"
                                        ),
                                        throw_storage: format!(
                                            "__tyrus_async_finally_throw_{outer_index}"
                                        ),
                                        return_storage: return_storage.clone(),
                                        first_in_finally: site_index == 0,
                                        final_in_finally,
                                    },
                                }
                            })
                            .collect(),
                    );
                }
            }
        }
        let context_and_body = match statement.kind() {
            StmtKind::Expr(expression) => {
                let ExprKind::If {
                    cond,
                    then_block,
                    else_block,
                } = expression.kind()
                else {
                    return None;
                };
                if first_await_expression(cond).is_some() {
                    return None;
                }
                let else_body = else_block.as_deref().unwrap_or_default();
                let then_suspends = first_await_in_block(then_block).is_some();
                let else_suspends = first_await_in_block(else_body).is_some();
                if then_suspends && else_suspends {
                    let mut sites = self.async_if_both_branches_sites(
                        outer_index,
                        cond,
                        then_block,
                        else_body,
                        None,
                    )?;
                    for site in &mut sites {
                        let AsyncAwaitKind::IfBothBranches {
                            contexts: site_contexts,
                            ..
                        } = &mut site.kind
                        else {
                            unreachable!()
                        };
                        *site_contexts = contexts.clone();
                    }
                    return Some(sites);
                }
                if !then_suspends && !else_suspends {
                    return None;
                }
                if then_suspends {
                    (
                        AsyncControlContext::If {
                            condition: cond.as_ref().clone(),
                            before: Vec::new(),
                            after: Vec::new(),
                            other: else_body.to_vec(),
                            selected_in_then: true,
                        },
                        then_block.as_slice(),
                    )
                } else {
                    (
                        AsyncControlContext::If {
                            condition: cond.as_ref().clone(),
                            before: Vec::new(),
                            after: Vec::new(),
                            other: then_block.clone(),
                            selected_in_then: false,
                        },
                        else_body,
                    )
                }
            }
            StmtKind::While { cond, body } if first_await_expression(cond).is_none() => (
                AsyncControlContext::While {
                    condition: cond.clone(),
                    before: Vec::new(),
                    after: Vec::new(),
                },
                body.as_slice(),
            ),
            StmtKind::DoWhile { body, cond } if first_await_expression(cond).is_none() => (
                AsyncControlContext::DoWhile {
                    condition: cond.clone(),
                    before: Vec::new(),
                    after: Vec::new(),
                },
                body.as_slice(),
            ),
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } if first_await_in_simple_async_statement(init).is_none()
                && first_await_expression(cond).is_none()
                && first_await_in_simple_async_statement(update).is_none() =>
            {
                (
                    AsyncControlContext::For {
                        init: init.clone(),
                        condition: cond.clone(),
                        update: update.clone(),
                        before: Vec::new(),
                        after: Vec::new(),
                    },
                    body.as_slice(),
                )
            }
            StmtKind::ForOf {
                name,
                iterable,
                body,
                ..
            } if first_await_expression(iterable).is_none()
                && matches!(iterable.kind(), ExprKind::Ident(_)) =>
            {
                let iterable_type = self.expr_type_hint(iterable)?;
                let Type::Array(element_type) = transparent_codegen_type(&iterable_type) else {
                    return None;
                };
                if !element_type.is_copy() {
                    return None;
                }
                (
                    AsyncControlContext::ForOf {
                        name: name.clone(),
                        iterable: iterable.clone(),
                        element_type: self.resolve_type(element_type),
                        before: Vec::new(),
                        after: Vec::new(),
                    },
                    body.as_slice(),
                )
            }
            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_type,
                catch_type_span: _,
                catch_body,
                finally_body,
            } if finally_body.as_deref().is_none_or(|body| {
                first_await_in_block(body).is_none() || direct_awaits_in_block(body).is_some()
            }) =>
            {
                (
                    AsyncControlContext::Try {
                        try_id: statement.span,
                        catch_binding: catch_binding.clone(),
                        catch_type: catch_type.clone(),
                        catch_body: catch_body.clone(),
                        finally_body: finally_body.clone().unwrap_or_default(),
                        before: Vec::new(),
                        after: Vec::new(),
                    },
                    try_body.as_slice(),
                )
            }
            _ => return None,
        };
        contexts.push(context_and_body.0);
        let result = self.async_descend_control_block(outer_index, context_and_body.1, contexts);
        contexts.pop();
        result
    }

    /// Builds independent continuation states for every direct suspension in both
    /// branches. The condition is evaluated once and dispatches directly to the
    /// first state of the selected path; subsequent states never visit the other
    /// branch and may therefore carry unrelated payload and binding types.
    fn async_if_both_branches_sites(
        &mut self,
        outer_index: usize,
        cond: &Expr,
        then_block: &[Stmt],
        else_block: &[Stmt],
        try_context: Option<AsyncTryContext>,
    ) -> Option<Vec<AsyncAwaitSite>> {
        let then_awaits = direct_awaits_in_block(then_block)?;
        let else_awaits = direct_awaits_in_block(else_block)?;
        if then_awaits.is_empty() || else_awaits.is_empty() {
            return None;
        }
        let if_id = cond.span;
        let total = then_awaits.len() + else_awaits.len();
        let mut sites = Vec::with_capacity(total);
        for (in_then, body, awaits) in [
            (true, then_block, &then_awaits),
            (false, else_block, &else_awaits),
        ] {
            for (site_index, (await_index, dependency, action)) in awaits.iter().enumerate() {
                let start = site_index
                    .checked_sub(1)
                    .map(|previous| awaits[previous].0 + 1)
                    .unwrap_or(0);
                let final_in_branch = site_index + 1 == awaits.len();
                let end = if final_in_branch {
                    body.len()
                } else {
                    awaits[site_index + 1].0
                };
                sites.push(AsyncAwaitSite {
                    outer_index,
                    dependency: dependency.clone(),
                    kind: AsyncAwaitKind::IfBothBranches {
                        contexts: Vec::new(),
                        enter_depth: 0,
                        exit_depth: 0,
                        if_id,
                        cond: cond.clone(),
                        before: body[start..*await_index].to_vec(),
                        after: body[await_index + 1..end].to_vec(),
                        action: action.clone(),
                        in_then,
                        first_in_if: in_then && site_index == 0,
                        first_in_branch: site_index == 0,
                        final_in_branch,
                        try_context: try_context.clone(),
                    },
                });
            }
        }
        Some(sites)
    }

    fn emit_async_suspend_dependency(
        &mut self,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        state: u64,
        expression: &Expr,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let dependency = self.emit_expr(expression)?.into_pointer_value();
        if matches!(expression.kind(), ExprKind::Ident(identifier) if self.load_var(identifier).is_some_and(|(_, ty)| async_promise_handle(&ty)))
        {
            let retain = self.declare_libc_fn(
                "tyrus_promise_retain",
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
                self.context.i32_type().const_int(state, false),
            )
            .unwrap();
        let task = poll.get_nth_param(2).unwrap().into_pointer_value();
        let await_dependency = self.declare_libc_fn(
            "tyrus_async_task_await",
            &[pointer.into(), pointer.into()],
            None,
        );
        self.builder
            .build_call(
                await_dependency,
                &[task.into(), dependency.into()],
                "async.await.register",
            )
            .unwrap();
        self.builder
            .build_return(Some(&self.context.i32_type().const_zero()))
            .unwrap();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_begin_finally(
        &mut self,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        state: u64,
        group: &AsyncFinallyAwaitGroup,
        pending_failure: Option<PointerValue<'ctx>>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let (mode_slot, _) = self
            .async_frame_slot(&group.mode_storage)
            .ok_or_else(|| "internal: async finally mode has no frame slot".to_string())?;
        let (failure_slot, _) = self
            .async_frame_slot(&group.failure_storage)
            .ok_or_else(|| "internal: async finally failure has no frame slot".to_string())?;
        self.builder
            .build_store(
                mode_slot,
                self.context
                    .i32_type()
                    .const_int(u64::from(pending_failure.is_some()), false),
            )
            .unwrap();
        self.builder
            .build_store(
                failure_slot,
                pending_failure.unwrap_or_else(|| pointer.const_null()),
            )
            .unwrap();
        if pending_failure.is_some() {
            let dependency_slot = self
                .builder
                .build_struct_gep(frame_type, frame, 1, "async.frame.dependency")
                .unwrap();
            self.builder
                .build_store(dependency_slot, pointer.const_null())
                .unwrap();
        }
        for statement in &group.sites[0].before {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(statement, poll)?;
        }
        if !self.current_block_terminated() {
            self.emit_async_suspend_dependency(
                poll,
                frame_type,
                frame,
                state_pointer,
                state,
                &group.sites[0].dependency,
            )?;
        }
        Ok(())
    }

    /// Record the type of every local an async body declares, in declaration order,
    /// so that the suspension scan can type an `await` whose operand is one of them.
    fn prescan_async_local_types(&mut self, body: &[Stmt]) {
        for statement in body {
            match statement.kind() {
                StmtKind::VarDecl {
                    name, ty, value, ..
                } => {
                    if let Ok(resolved) = self.resolve_binding_type(ty, value.as_ref()) {
                        self.async_prescan_types.insert(name.clone(), resolved);
                    }
                }
                StmtKind::ArrayDestructure {
                    bindings, value, ..
                } => {
                    // `let [tx, rx] = channel<T>();` needs `tx`/`rx`'s element
                    // types available before the destructure statement itself
                    // runs, the same way a plain `VarDecl` above does — an
                    // `await` on `tx`/`rx` later in the body would otherwise
                    // reach `emit_expr` as a bare, unrecognized `Await`.
                    if let Some(tuple_ty) =
                        self.expr_type_hint(value).map(|ty| self.resolve_type(&ty))
                    {
                        if let Type::Tuple(elements) = transparent_codegen_type(&tuple_ty) {
                            for (binding, element_ty) in bindings.iter().zip(elements.iter()) {
                                self.async_prescan_types
                                    .insert(binding.name.clone(), element_ty.clone());
                            }
                        }
                    }
                }
                StmtKind::Expr(expr) => {
                    if let ExprKind::If {
                        then_block,
                        else_block,
                        ..
                    } = expr.kind()
                    {
                        self.prescan_async_local_types(then_block);
                        if let Some(else_block) = else_block {
                            self.prescan_async_local_types(else_block);
                        }
                    }
                }
                StmtKind::While { body, .. }
                | StmtKind::DoWhile { body, .. }
                | StmtKind::ForOf { body, .. }
                | StmtKind::ForIn { body, .. } => self.prescan_async_local_types(body),
                StmtKind::For { init, body, .. } => {
                    self.prescan_async_local_types(std::slice::from_ref(init));
                    self.prescan_async_local_types(body);
                }
                StmtKind::Switch { cases, default, .. } => {
                    for case in cases {
                        self.prescan_async_local_types(&case.body);
                    }
                    if let Some(default) = default {
                        self.prescan_async_local_types(default);
                    }
                }
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                } => {
                    self.prescan_async_local_types(try_body);
                    self.prescan_async_local_types(catch_body);
                    if let Some(finally_body) = finally_body {
                        self.prescan_async_local_types(finally_body);
                    }
                }
                _ => {}
            }
        }
    }

    /// Rewrites the await form of `onfail` into the existing async try/catch
    /// representation before suspension sites and frame locals are collected.
    /// The deferred outer binding is initialized only by the success assignment;
    /// the catch binding shadows it for the handler, exactly matching the
    /// source-level contextual scope.
    fn lower_async_onfail_body(
        &mut self,
        body: &[Stmt],
        payload_type: &Type,
    ) -> Result<Vec<Stmt>, String> {
        let mut lowered = Vec::with_capacity(body.len());
        for statement in body {
            let StmtKind::VarDecl {
                name,
                ty,
                value: Some(value),
                onfail: Some(onfail),
                ..
            } = statement.kind()
            else {
                lowered.push(statement.clone());
                continue;
            };
            let exception = match value.kind() {
                ExprKind::Await(_) => Some(Type::Named("Error".to_string())),
                ExprKind::FnCall { callee, .. } => self
                    .fn_throws
                    .get(callee)
                    .filter(|effects| effects.len() == 1)
                    .map(|effects| effects[0].clone()),
                _ => None,
            };
            let Some(exception) = exception else {
                lowered.push(statement.clone());
                continue;
            };
            let binding_ty = self.resolve_binding_type(ty, Some(value))?;
            lowered.push(Stmt::synthetic(StmtKind::VarDecl {
                mutable: true,
                name: name.clone(),
                ty: binding_ty,
                value: None,
                onfail: None,
            }));
            let mut catch_body = match &onfail.handler {
                OnFailHandler::Expr(handler) => {
                    vec![Stmt::synthetic(StmtKind::Expr(handler.clone()))]
                }
                OnFailHandler::Block(handler) => handler.clone(),
            };
            catch_body.push(
                if matches!(transparent_codegen_type(payload_type), Type::Void) {
                    Stmt::synthetic(StmtKind::Return(None))
                } else {
                    Stmt::synthetic(StmtKind::Throw(Expr::synthetic(ExprKind::Ident(
                        name.clone(),
                    ))))
                },
            );
            lowered.push(Stmt::synthetic(StmtKind::TryCatch {
                try_body: vec![Stmt::synthetic(StmtKind::Assign {
                    name: name.clone(),
                    op: tyrus_core::ast::AssignOp::Assign,
                    value: value.clone(),
                })],
                catch_binding: name.clone(),
                catch_type: exception,
                // Lowered here rather than written by the user, so there is no
                // annotation to point a diagnostic at.
                catch_type_span: tyrus_core::span::Span::default(),
                catch_body,
                finally_body: None,
            }));
        }
        Ok(lowered)
    }

    fn async_switch_await_sites(
        &mut self,
        outer_index: usize,
        expr: &Expr,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        context: Option<AsyncSwitchContext>,
    ) -> Vec<AsyncAwaitSite> {
        let switch_id = expr.span;
        let subject_type = self
            .expr_type_hint(expr)
            .map(|subject_type| self.resolve_type(&subject_type));
        let subject = match expr.kind() {
            ExprKind::Await(dependency) if first_await_expression(dependency).is_none() => {
                subject_type
                    .clone()
                    .map(|subject_type| (dependency.as_ref().clone(), subject_type))
            }
            _ => None,
        };
        let mut continuation_cases = cases.to_vec();
        let mut case_awaits = Vec::new();
        for (case_index, case) in continuation_cases.iter_mut().enumerate() {
            let mut expression_id = 0usize;
            assign_async_expression_ids(
                &mut case.value,
                outer_index.wrapping_mul(1024).wrapping_add(case_index),
                &mut expression_id,
            );
            let expression = case.value.clone();
            let mut awaited = Vec::new();
            collect_await_expressions(&expression, &mut awaited);
            let awaited_count = awaited.len();
            for (await_index, awaited) in awaited.into_iter().enumerate() {
                let ExprKind::Await(dependency) = awaited.kind() else {
                    continue;
                };
                let Some(promise_type) = self.expr_type_hint(dependency) else {
                    continue;
                };
                let Some(payload) =
                    promise_payload_type(transparent_codegen_type(&promise_type)).cloned()
                else {
                    continue;
                };
                let payload = self.resolve_type(&payload);
                if !payload.is_copy() && !self.async_owned_value_supported(&payload) {
                    continue;
                }
                let mut prefix_expressions = Vec::new();
                collect_prefixes_before_await(&expression, awaited.span, &mut prefix_expressions);
                let Some(prefixes) = prefix_expressions
                    .into_iter()
                    .filter(|prefix| async_prefix_requires_storage(prefix))
                    .map(|prefix| {
                        let ty = self
                            .expr_type_hint(prefix)
                            .map(|ty| self.resolve_type(&ty))?;
                        ty.is_copy().then(|| (prefix.clone(), ty))
                    })
                    .collect::<Option<Vec<_>>>()
                else {
                    continue;
                };
                let guard = (awaited_count == 1)
                    .then(|| conditional_guard_for_await(&expression, awaited.span))
                    .flatten();
                case_awaits.push((
                    case_index,
                    dependency.as_ref().clone(),
                    awaited.span,
                    payload,
                    prefixes,
                    guard,
                    await_index + 1 == awaited_count,
                ));
            }
        }
        let subject_storage = (!case_awaits.is_empty()).then(|| {
            format!(
                "__tyrus_async_switch_subject_{outer_index}_{}_{}",
                switch_id.start, switch_id.end
            )
        });
        let clause_sites =
            direct_awaits_in_switch(cases, default, default_index).unwrap_or_default();
        let clause_site_count = clause_sites.len();
        let mut sites = Vec::with_capacity(
            clause_site_count + case_awaits.len() + usize::from(subject.is_some()),
        );
        if let Some((dependency, subject_type)) = subject {
            sites.push(AsyncAwaitSite {
                outer_index,
                dependency,
                kind: AsyncAwaitKind::SwitchSubject {
                    switch_id,
                    cases: continuation_cases.clone(),
                    default: default.clone(),
                    default_index,
                    subject_type,
                    subject_storage: subject_storage.clone(),
                    context: context.clone(),
                },
            });
        }
        let subject_suspends = !sites.is_empty();
        if let (Some(subject_type), Some(subject_storage)) =
            (subject_type.clone(), subject_storage.clone())
        {
            sites.extend(case_awaits.into_iter().enumerate().map(
                |(
                    await_index,
                    (
                        case_index,
                        dependency,
                        span,
                        payload_type,
                        prefixes,
                        guard,
                        final_in_case_expression,
                    ),
                )| AsyncAwaitSite {
                    outer_index,
                    dependency,
                    kind: AsyncAwaitKind::SwitchCaseExpression {
                        switch_id,
                        expr: expr.clone(),
                        cases: continuation_cases.clone(),
                        default: default.clone(),
                        default_index,
                        subject_type: subject_type.clone(),
                        subject_storage: subject_storage.clone(),
                        case_index,
                        span,
                        payload_type,
                        prefixes,
                        guard,
                        final_in_case_expression,
                        first_in_switch: !subject_suspends && await_index == 0,
                        context: context.clone(),
                    },
                },
            ));
        }
        let dispatch_suspends = !sites.is_empty();
        sites.extend(
            clause_sites
                .into_iter()
                .enumerate()
                .map(|(site_index, site)| AsyncAwaitSite {
                    outer_index,
                    dependency: site.dependency,
                    kind: AsyncAwaitKind::Switch {
                        switch_id,
                        expr: expr.clone(),
                        cases: continuation_cases.clone(),
                        default: default.clone(),
                        default_index,
                        await_clause: site.await_clause,
                        previous: site.previous,
                        before: site.before,
                        after: site.after,
                        action: site.action,
                        first_in_clause: site.first_in_clause,
                        final_in_clause: site.final_in_clause,
                        first_in_switch: !dispatch_suspends && site_index == 0,
                        final_in_switch: site_index + 1 == clause_site_count,
                        entry_guard: site.entry_guard,
                        context: context.clone(),
                    },
                }),
        );
        sites
    }

    fn async_switch_in_context_block<F>(
        &mut self,
        outer_index: usize,
        body: &[Stmt],
        context: F,
    ) -> Vec<AsyncAwaitSite>
    where
        F: FnOnce(Vec<Stmt>, Vec<Stmt>) -> AsyncSwitchContext,
    {
        let mut found = None;
        for (index, statement) in body.iter().enumerate() {
            if matches!(statement.kind(), StmtKind::Switch { .. }) {
                if found.is_some() {
                    return Vec::new();
                }
                found = Some((index, statement));
            } else if first_await_in_block(std::slice::from_ref(statement)).is_some() {
                return Vec::new();
            }
        }
        let Some((index, statement)) = found else {
            return Vec::new();
        };
        let StmtKind::Switch {
            expr,
            cases,
            default,
            default_index,
        } = statement.kind()
        else {
            return Vec::new();
        };
        self.async_switch_await_sites(
            outer_index,
            expr,
            cases,
            default,
            *default_index,
            Some(context(body[..index].to_vec(), body[index + 1..].to_vec())),
        )
    }

    fn collect_async_await_sites(&mut self, body: &[Stmt]) -> Vec<AsyncAwaitSite> {
        body.iter()
            .enumerate()
            .flat_map(|(outer_index, stmt)| match stmt.kind() {
                StmtKind::Expr(expr) => match expr.kind() {
                    ExprKind::Await(dependency) if first_await_expression(dependency).is_none() => {
                        vec![AsyncAwaitSite {
                            outer_index,
                            dependency: dependency.as_ref().clone(),
                            kind: AsyncAwaitKind::Direct { returns: false },
                        }]
                    }
                    ExprKind::If {
                        cond,
                        then_block,
                        else_block,
                    } if first_await_expression(cond).is_some()
                        && first_await_in_block(then_block).is_none()
                        && else_block
                            .as_deref()
                            .is_none_or(|body| first_await_in_block(body).is_none()) =>
                    {
                        let condition = match cond.kind() {
                            ExprKind::Await(dependency)
                                if first_await_expression(dependency).is_none() =>
                            {
                                Some((dependency.as_ref().clone(), None))
                            }
                            _ => self.async_nested_condition(cond, outer_index).and_then(
                                |(dependency, condition)| {
                                    condition
                                        .guard
                                        .is_none()
                                        .then_some((dependency, Some(condition)))
                                },
                            ),
                        };
                        condition
                            .map(|(dependency, condition)| {
                                vec![AsyncAwaitSite {
                                    outer_index,
                                    dependency,
                                    kind: AsyncAwaitKind::IfCondition {
                                        then_block: then_block.clone(),
                                        else_block: else_block.clone().unwrap_or_default(),
                                        condition,
                                    },
                                }]
                            })
                            .unwrap_or_default()
                    }
                    ExprKind::If {
                        cond,
                        then_block,
                        else_block,
                    } if first_await_expression(cond).is_none() => {
                        if let Some(else_block) = else_block.as_deref() {
                            if let Some(sites) = self.async_if_both_branches_sites(
                                outer_index,
                                cond,
                                then_block,
                                else_block,
                                None,
                            ) {
                                return sites;
                            }
                        }
                        let direct = self.async_if_branch_await_site(
                            stmt,
                            outer_index,
                            cond,
                            then_block,
                            else_block.as_deref(),
                            None,
                            None,
                        );
                        if !direct.is_empty() {
                            return direct;
                        }
                        let other = else_block.clone().unwrap_or_default();
                        let nested = self.async_switch_in_context_block(
                            outer_index,
                            then_block,
                            |before, after| AsyncSwitchContext::If {
                                cond: cond.as_ref().clone(),
                                before,
                                after,
                                other: other.clone(),
                                switch_in_then: true,
                            },
                        );
                        if !nested.is_empty() {
                            return nested;
                        }
                        let Some(else_block) = else_block.as_deref() else {
                            return self.async_recursive_control_await_sites(outer_index, stmt);
                        };
                        let nested = self.async_switch_in_context_block(
                            outer_index,
                            else_block,
                            |before, after| AsyncSwitchContext::If {
                                cond: cond.as_ref().clone(),
                                before,
                                after,
                                other: then_block.clone(),
                                switch_in_then: false,
                            },
                        );
                        if nested.is_empty() {
                            self.async_recursive_control_await_sites(outer_index, stmt)
                        } else {
                            nested
                        }
                    }
                    _ => self.async_expression_await_sites(stmt, outer_index),
                },
                StmtKind::VarDecl {
                    name,
                    ty,
                    value: Some(value),
                    ..
                } => match value.kind() {
                    ExprKind::Await(dependency) if first_await_expression(dependency).is_none() => {
                        self.resolve_binding_type(ty, Some(value))
                            .ok()
                            .map(|ty| {
                                vec![AsyncAwaitSite {
                                    outer_index,
                                    dependency: dependency.as_ref().clone(),
                                    kind: AsyncAwaitKind::Binding {
                                        name: name.clone(),
                                        ty,
                                    },
                                }]
                            })
                            .unwrap_or_default()
                    }
                    _ => self.async_expression_await_sites(stmt, outer_index),
                },
                StmtKind::Assign {
                    name,
                    op: AssignOp::Assign,
                    value,
                } => match value.kind() {
                    ExprKind::Await(dependency) if first_await_expression(dependency).is_none() => {
                        vec![AsyncAwaitSite {
                            outer_index,
                            dependency: dependency.as_ref().clone(),
                            kind: AsyncAwaitKind::Assignment { name: name.clone() },
                        }]
                    }
                    _ => self.async_expression_await_sites(stmt, outer_index),
                },
                StmtKind::Return(Some(expr)) => match expr.kind() {
                    ExprKind::Await(dependency) if first_await_expression(dependency).is_none() => {
                        vec![AsyncAwaitSite {
                            outer_index,
                            dependency: dependency.as_ref().clone(),
                            kind: AsyncAwaitKind::Direct { returns: true },
                        }]
                    }
                    _ => self.async_expression_await_sites(stmt, outer_index),
                },
                StmtKind::While { cond, body } => match cond.kind() {
                    ExprKind::Await(dependency)
                        if body.iter().all(|statement| {
                            first_await_in_simple_async_statement(statement).is_none()
                        }) =>
                    {
                        vec![AsyncAwaitSite {
                            outer_index,
                            dependency: dependency.as_ref().clone(),
                            kind: AsyncAwaitKind::WhileCondition {
                                body: body.clone(),
                                condition: None,
                            },
                        }]
                    }
                    _ if first_await_expression(cond).is_some()
                        && body.iter().all(|statement| {
                            first_await_in_simple_async_statement(statement).is_none()
                        }) =>
                    {
                        self.async_nested_condition(cond, outer_index)
                            .map(|(dependency, condition)| {
                                vec![AsyncAwaitSite {
                                    outer_index,
                                    dependency,
                                    kind: AsyncAwaitKind::WhileCondition {
                                        body: body.clone(),
                                        condition: Some(condition),
                                    },
                                }]
                            })
                            .unwrap_or_default()
                    }
                    _ if first_await_expression(cond).is_none() => {
                        let direct = direct_awaits_in_block(body)
                            .map(|sites| {
                                sites
                                    .iter()
                                    .enumerate()
                                    .map(|(site_index, (await_index, dependency, action))| {
                                        let start = site_index
                                            .checked_sub(1)
                                            .map(|previous| sites[previous].0 + 1)
                                            .unwrap_or(0);
                                        let final_in_body = site_index + 1 == sites.len();
                                        AsyncAwaitSite {
                                            outer_index,
                                            dependency: dependency.clone(),
                                            kind: AsyncAwaitKind::WhileBody {
                                                cond: cond.clone(),
                                                before: body[start..*await_index].to_vec(),
                                                after: final_in_body
                                                    .then(|| body[await_index + 1..].to_vec())
                                                    .unwrap_or_default(),
                                                action: action.clone(),
                                                first_in_body: site_index == 0,
                                                final_in_body,
                                            },
                                        }
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();
                        if !direct.is_empty() {
                            direct
                        } else {
                            let nested_switch = self.async_switch_in_context_block(
                                outer_index,
                                body,
                                |before, after| AsyncSwitchContext::While {
                                    cond: cond.clone(),
                                    before,
                                    after,
                                },
                            );
                            if nested_switch.is_empty() {
                                let nested_if = self.async_if_in_control_body_await_sites(
                                    outer_index,
                                    body,
                                    AsyncControlContext::While {
                                        condition: cond.clone(),
                                        before: Vec::new(),
                                        after: Vec::new(),
                                    },
                                );
                                if nested_if.is_empty() {
                                    self.async_recursive_control_await_sites(outer_index, stmt)
                                } else {
                                    nested_if
                                }
                            } else {
                                nested_switch
                            }
                        }
                    }
                    _ => Vec::new(),
                },
                StmtKind::DoWhile { body, cond } => match cond.kind() {
                    ExprKind::Await(dependency)
                        if body.iter().all(|statement| {
                            first_await_in_simple_async_statement(statement).is_none()
                        }) =>
                    {
                        vec![AsyncAwaitSite {
                            outer_index,
                            dependency: dependency.as_ref().clone(),
                            kind: AsyncAwaitKind::DoWhileCondition {
                                body: body.clone(),
                                condition: None,
                            },
                        }]
                    }
                    _ if first_await_expression(cond).is_some()
                        && body.iter().all(|statement| {
                            first_await_in_simple_async_statement(statement).is_none()
                        }) =>
                    {
                        self.async_nested_condition(cond, outer_index)
                            .map(|(dependency, condition)| {
                                vec![AsyncAwaitSite {
                                    outer_index,
                                    dependency,
                                    kind: AsyncAwaitKind::DoWhileCondition {
                                        body: body.clone(),
                                        condition: Some(condition),
                                    },
                                }]
                            })
                            .unwrap_or_default()
                    }
                    _ if first_await_expression(cond).is_none() => {
                        let direct = direct_awaits_in_block(body)
                            .map(|sites| {
                                sites
                                    .iter()
                                    .enumerate()
                                    .map(|(site_index, (await_index, dependency, action))| {
                                        let start = site_index
                                            .checked_sub(1)
                                            .map(|previous| sites[previous].0 + 1)
                                            .unwrap_or(0);
                                        let final_in_body = site_index + 1 == sites.len();
                                        AsyncAwaitSite {
                                            outer_index,
                                            dependency: dependency.clone(),
                                            kind: AsyncAwaitKind::DoWhileBody {
                                                cond: cond.clone(),
                                                before: body[start..*await_index].to_vec(),
                                                after: final_in_body
                                                    .then(|| body[await_index + 1..].to_vec())
                                                    .unwrap_or_default(),
                                                action: action.clone(),
                                                first_in_body: site_index == 0,
                                                final_in_body,
                                            },
                                        }
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();
                        if !direct.is_empty() {
                            direct
                        } else {
                            let nested_switch = self.async_switch_in_context_block(
                                outer_index,
                                body,
                                |before, after| AsyncSwitchContext::DoWhile {
                                    cond: cond.clone(),
                                    before,
                                    after,
                                },
                            );
                            if nested_switch.is_empty() {
                                let nested_if = self.async_if_in_control_body_await_sites(
                                    outer_index,
                                    body,
                                    AsyncControlContext::DoWhile {
                                        condition: cond.clone(),
                                        before: Vec::new(),
                                        after: Vec::new(),
                                    },
                                );
                                if nested_if.is_empty() {
                                    self.async_recursive_control_await_sites(outer_index, stmt)
                                } else {
                                    nested_if
                                }
                            } else {
                                nested_switch
                            }
                        }
                    }
                    _ => Vec::new(),
                },
                StmtKind::For {
                    init,
                    cond,
                    update,
                    body,
                } => match cond.kind() {
                    ExprKind::Await(dependency)
                        if first_await_in_simple_async_statement(init).is_none()
                            && first_await_in_simple_async_statement(update).is_none()
                            && body.iter().all(|statement| {
                                first_await_in_simple_async_statement(statement).is_none()
                            }) =>
                    {
                        vec![AsyncAwaitSite {
                            outer_index,
                            dependency: dependency.as_ref().clone(),
                            kind: AsyncAwaitKind::ForCondition {
                                init: init.clone(),
                                update: update.clone(),
                                body: body.clone(),
                                condition: None,
                            },
                        }]
                    }
                    _ if first_await_expression(cond).is_some()
                        && first_await_in_simple_async_statement(init).is_none()
                        && first_await_in_simple_async_statement(update).is_none()
                        && body.iter().all(|statement| {
                            first_await_in_simple_async_statement(statement).is_none()
                        }) =>
                    {
                        self.async_nested_condition(cond, outer_index)
                            .map(|(dependency, condition)| {
                                vec![AsyncAwaitSite {
                                    outer_index,
                                    dependency,
                                    kind: AsyncAwaitKind::ForCondition {
                                        init: init.clone(),
                                        update: update.clone(),
                                        body: body.clone(),
                                        condition: Some(condition),
                                    },
                                }]
                            })
                            .unwrap_or_default()
                    }
                    _ if first_await_in_simple_async_statement(init).is_none()
                        && first_await_expression(cond).is_none()
                        && first_await_in_simple_async_statement(update).is_none() =>
                    {
                        let direct = direct_awaits_in_block(body)
                            .map(|sites| {
                                sites
                                    .iter()
                                    .enumerate()
                                    .map(|(site_index, (await_index, dependency, action))| {
                                        let start = site_index
                                            .checked_sub(1)
                                            .map(|previous| sites[previous].0 + 1)
                                            .unwrap_or(0);
                                        let final_in_body = site_index + 1 == sites.len();
                                        AsyncAwaitSite {
                                            outer_index,
                                            dependency: dependency.clone(),
                                            kind: AsyncAwaitKind::ForBody {
                                                init: init.clone(),
                                                cond: cond.clone(),
                                                update: update.clone(),
                                                before: body[start..*await_index].to_vec(),
                                                after: final_in_body
                                                    .then(|| body[await_index + 1..].to_vec())
                                                    .unwrap_or_default(),
                                                action: action.clone(),
                                                first_in_body: site_index == 0,
                                                final_in_body,
                                            },
                                        }
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();
                        if !direct.is_empty() {
                            direct
                        } else {
                            let nested_switch = self.async_switch_in_context_block(
                                outer_index,
                                body,
                                |before, after| AsyncSwitchContext::For {
                                    init: init.clone(),
                                    cond: cond.clone(),
                                    update: update.clone(),
                                    before,
                                    after,
                                },
                            );
                            if nested_switch.is_empty() {
                                let nested_if = self.async_if_in_control_body_await_sites(
                                    outer_index,
                                    body,
                                    AsyncControlContext::For {
                                        init: init.clone(),
                                        condition: cond.clone(),
                                        update: update.clone(),
                                        before: Vec::new(),
                                        after: Vec::new(),
                                    },
                                );
                                if nested_if.is_empty() {
                                    self.async_recursive_control_await_sites(outer_index, stmt)
                                } else {
                                    nested_if
                                }
                            } else {
                                nested_switch
                            }
                        }
                    }
                    _ => Vec::new(),
                },
                StmtKind::ForOf {
                    name,
                    iterable,
                    body: loop_body,
                    ..
                } if first_await_expression(iterable).is_none()
                    && matches!(iterable.kind(), ExprKind::Ident(_)) =>
                {
                    let iterable_type = self.expr_type_hint(iterable).or_else(|| {
                        let ExprKind::Ident(iterable_name) = iterable.kind() else {
                            return None;
                        };
                        body[..outer_index].iter().find_map(|previous| {
                            let StmtKind::VarDecl {
                                name, ty, value, ..
                            } = previous.kind()
                            else {
                                return None;
                            };
                            (name == iterable_name)
                                .then(|| self.resolve_binding_type(ty, value.as_ref()).ok())
                                .flatten()
                        })
                    });
                    let element_type =
                        iterable_type.and_then(|ty| match transparent_codegen_type(&ty) {
                            Type::Array(element) if element.is_copy() => {
                                Some(self.resolve_type(element))
                            }
                            _ => None,
                        });
                    element_type
                        .map(|element_type| {
                            let direct = direct_awaits_in_block(loop_body)
                                .map(|sites| {
                                    sites
                                        .iter()
                                        .enumerate()
                                        .map(|(site_index, (await_index, dependency, action))| {
                                            let start = site_index
                                                .checked_sub(1)
                                                .map(|previous| sites[previous].0 + 1)
                                                .unwrap_or(0);
                                            let final_in_body = site_index + 1 == sites.len();
                                            AsyncAwaitSite {
                                                outer_index,
                                                dependency: dependency.clone(),
                                                kind: AsyncAwaitKind::ForOfBody {
                                                    name: name.clone(),
                                                    iterable: iterable.clone(),
                                                    element_type: element_type.clone(),
                                                    before: loop_body[start..*await_index].to_vec(),
                                                    after: final_in_body
                                                        .then(|| {
                                                            loop_body[await_index + 1..].to_vec()
                                                        })
                                                        .unwrap_or_default(),
                                                    action: action.clone(),
                                                    first_in_body: site_index == 0,
                                                    final_in_body,
                                                },
                                            }
                                        })
                                        .collect::<Vec<_>>()
                                })
                                .unwrap_or_default();
                            if !direct.is_empty() {
                                direct
                            } else {
                                let nested_switch = self.async_switch_in_context_block(
                                    outer_index,
                                    loop_body,
                                    |before, after| AsyncSwitchContext::ForOf {
                                        name: name.clone(),
                                        iterable: iterable.clone(),
                                        element_type: element_type.clone(),
                                        before,
                                        after,
                                    },
                                );
                                if nested_switch.is_empty() {
                                    let nested_if = self.async_if_in_control_body_await_sites(
                                        outer_index,
                                        loop_body,
                                        AsyncControlContext::ForOf {
                                            name: name.clone(),
                                            iterable: iterable.clone(),
                                            element_type: element_type.clone(),
                                            before: Vec::new(),
                                            after: Vec::new(),
                                        },
                                    );
                                    if nested_if.is_empty() {
                                        self.async_recursive_control_await_sites(outer_index, stmt)
                                    } else {
                                        nested_if
                                    }
                                } else {
                                    nested_switch
                                }
                            }
                        })
                        .unwrap_or_default()
                }
                StmtKind::Switch {
                    expr,
                    cases,
                    default,
                    default_index,
                } => self.async_switch_await_sites(
                    outer_index,
                    expr,
                    cases,
                    default,
                    *default_index,
                    None,
                ),
                StmtKind::TryCatch {
                    try_body,
                    catch_binding,
                    catch_type,
                    catch_type_span: _,
                    catch_body,
                    finally_body,
                } => {
                    if first_await_in_block(try_body).is_none()
                        && first_await_in_block(catch_body).is_none()
                    {
                        if let Some(finally_sites) = finally_body
                            .as_deref()
                            .and_then(direct_awaits_in_block)
                            .filter(|sites| !sites.is_empty())
                        {
                            let return_storage = self
                                .return_types
                                .last()
                                .filter(|ty| !matches!(transparent_codegen_type(ty), Type::Void))
                                .map(|_| format!("__tyrus_async_finally_return_{outer_index}"));
                            return finally_sites
                                .iter()
                                .enumerate()
                                .map(|(site_index, (await_index, dependency, action))| {
                                    let start = site_index
                                        .checked_sub(1)
                                        .map(|previous| finally_sites[previous].0 + 1)
                                        .unwrap_or(0);
                                    let final_in_finally = site_index + 1 == finally_sites.len();
                                    AsyncAwaitSite {
                                        outer_index,
                                        dependency: dependency.clone(),
                                        kind: AsyncAwaitKind::FinallyCompletion {
                                            contexts: Vec::new(),
                                            enter_depth: 0,
                                            exit_depth: 0,
                                            try_body: try_body.clone(),
                                            catch_binding: catch_binding.clone(),
                                            catch_type: catch_type.clone(),
                                            catch_body: catch_body.clone(),
                                            before: finally_body.as_ref().unwrap()
                                                [start..*await_index]
                                                .to_vec(),
                                            after: final_in_finally
                                                .then(|| {
                                                    finally_body.as_ref().unwrap()
                                                        [await_index + 1..]
                                                        .to_vec()
                                                })
                                                .unwrap_or_default(),
                                            action: action.clone(),
                                            mode_storage: format!(
                                                "__tyrus_async_finally_mode_{outer_index}"
                                            ),
                                            throw_storage: format!(
                                                "__tyrus_async_finally_throw_{outer_index}"
                                            ),
                                            return_storage: return_storage.clone(),
                                            first_in_finally: site_index == 0,
                                            final_in_finally,
                                        },
                                    }
                                })
                                .collect();
                        }
                    }
                    let lowerable_handlers = (first_await_in_block(catch_body).is_none()
                        || direct_awaits_in_block(catch_body).is_some())
                        && finally_body.as_deref().is_none_or(|body| {
                            first_await_in_block(body).is_none()
                                || direct_awaits_in_block(body).is_some()
                        });
                    if lowerable_handlers {
                        let nested = self.async_switch_in_context_block(
                            outer_index,
                            try_body,
                            |before, after| AsyncSwitchContext::Try {
                                before,
                                after,
                                catch_binding: catch_binding.clone(),
                                catch_type: catch_type.clone(),
                                catch_body: catch_body.clone(),
                                finally_body: finally_body.clone().unwrap_or_default(),
                            },
                        );
                        if !nested.is_empty() {
                            return nested;
                        }
                    }
                    // Each suspension in the try body carries what to do with the value
                    // it resumes with: discard it, bind it (`const value = await p;`) or
                    // assign it. A suspension anywhere else in the statement — nested in
                    // an expression, say — has no lowering, and the analyzer reports it.
                    let sites = direct_awaits_in_block(try_body).filter(|sites| !sites.is_empty());
                    let Some(sites) = sites else {
                        // A try body whose only suspension is a single `if` reuses the
                        // if-branch lowering, but tags each site with the try's catch and
                        // finally so a rejection routes to the local `catch`.
                        if let [only] = &try_body[..] {
                            if let StmtKind::Expr(expression) = only.kind() {
                                if let ExprKind::If {
                                    cond,
                                    then_block,
                                    else_block,
                                } = expression.kind()
                                {
                                    if first_await_expression(cond).is_none() {
                                        let finally = finally_body
                                            .as_ref()
                                            .filter(|body| first_await_in_block(body).is_none())
                                            .cloned()
                                            .unwrap_or_default();
                                        let context = AsyncTryContext {
                                            catch_binding: catch_binding.clone(),
                                            catch_type: catch_type.clone(),
                                            catch_body: catch_body.clone(),
                                            finally_body: finally,
                                        };
                                        let context = Some(context);
                                        if let Some(else_block) = else_block.as_deref() {
                                            if let Some(sites) = self.async_if_both_branches_sites(
                                                outer_index,
                                                cond,
                                                then_block,
                                                else_block,
                                                context.clone(),
                                            ) {
                                                return sites;
                                            }
                                        }
                                        return self.async_if_branch_await_site(
                                            only,
                                            outer_index,
                                            cond,
                                            then_block,
                                            else_block.as_deref(),
                                            context,
                                            None,
                                        );
                                    }
                                }
                            }
                        }
                        return Vec::new();
                    };
                    sites
                        .iter()
                        .enumerate()
                        .map(|(site_index, (await_index, dependency, action))| {
                            let start = site_index
                                .checked_sub(1)
                                .map(|previous| sites[previous].0 + 1)
                                .unwrap_or(0);
                            let final_in_try = site_index + 1 == sites.len();
                            AsyncAwaitSite {
                                outer_index,
                                dependency: dependency.clone(),
                                kind: AsyncAwaitKind::Try {
                                    before: try_body[start..*await_index].to_vec(),
                                    after: final_in_try
                                        .then(|| try_body[await_index + 1..].to_vec())
                                        .unwrap_or_default(),
                                    catch_binding: catch_binding.clone(),
                                    catch_type: catch_type.clone(),
                                    catch_body: catch_body.clone(),
                                    finally_body: finally_body
                                        .as_ref()
                                        .filter(|body| !block_contains_simple_async_await(body))
                                        .cloned()
                                        .unwrap_or_default(),
                                    action: action.clone(),
                                    final_in_try,
                                },
                            }
                        })
                        .collect()
                }
                _ => self.async_expression_await_sites(stmt, outer_index),
            })
            .collect()
    }

    fn collect_async_catch_await_groups(
        &self,
        body: &[Stmt],
        await_sites: &[AsyncAwaitSite],
    ) -> Vec<AsyncCatchAwaitGroup> {
        let collect_sites = |catch_body: &[Stmt]| {
            let sites = direct_awaits_in_block(catch_body)?;
            (!sites.is_empty()).then(|| {
                sites
                    .iter()
                    .enumerate()
                    .map(|(site_index, (await_index, dependency, action))| {
                        let start = site_index
                            .checked_sub(1)
                            .map(|previous| sites[previous].0 + 1)
                            .unwrap_or(0);
                        let final_in_catch = site_index + 1 == sites.len();
                        AsyncCatchAwaitSite {
                            dependency: dependency.clone(),
                            before: catch_body[start..*await_index].to_vec(),
                            after: final_in_catch
                                .then(|| catch_body[await_index + 1..].to_vec())
                                .unwrap_or_default(),
                            action: action.clone(),
                            final_in_catch,
                        }
                    })
                    .collect::<Vec<_>>()
            })
        };
        let mut groups = body
            .iter()
            .enumerate()
            .filter_map(|(outer_index, statement)| {
                let StmtKind::TryCatch {
                    try_body,
                    catch_binding,
                    catch_type,
                    catch_type_span: _,
                    catch_body,
                    finally_body,
                    ..
                } = statement.kind()
                else {
                    return None;
                };
                let suspending_try = await_sites.iter().any(|site| {
                    site.outer_index == outer_index
                        && matches!(site.kind, AsyncAwaitKind::Try { .. })
                });
                let suspending_if = await_sites.iter().any(|site| {
                    site.outer_index == outer_index
                        && matches!(
                            site.kind,
                            AsyncAwaitKind::IfBranch {
                                try_context: Some(_),
                                ..
                            } | AsyncAwaitKind::IfBothBranches {
                                try_context: Some(_),
                                ..
                            }
                        )
                });
                let suspending_switch = await_sites.iter().any(|site| {
                    site.outer_index == outer_index
                        && matches!(
                            site.kind,
                            AsyncAwaitKind::SwitchSubject {
                                context: Some(AsyncSwitchContext::Try { .. }),
                                ..
                            } | AsyncAwaitKind::SwitchCaseExpression {
                                context: Some(AsyncSwitchContext::Try { .. }),
                                ..
                            } | AsyncAwaitKind::Switch {
                                context: Some(AsyncSwitchContext::Try { .. }),
                                ..
                            }
                        )
                });
                let synchronous_try = first_await_in_block(try_body).is_none();
                if !suspending_try && !suspending_if && !suspending_switch && !synchronous_try {
                    return None;
                }
                let sites = collect_sites(catch_body)?;
                Some(AsyncCatchAwaitGroup {
                    outer_index,
                    recursive_try_depth: None,
                    recursive_try_id: None,
                    catch_binding: catch_binding.clone(),
                    catch_type: catch_type.clone(),
                    storage_name: format!("__tyrus_async_catch_error_{outer_index}"),
                    finally_body: finally_body
                        .as_ref()
                        .filter(|body| !block_contains_simple_async_await(body))
                        .cloned()
                        .unwrap_or_default(),
                    finally_at_recovered: suspending_if,
                    sites,
                })
            })
            .collect::<Vec<_>>();
        let mut recursive_groups = HashSet::new();
        for site in await_sites {
            let Some(contexts) = control_flow_contexts(site) else {
                continue;
            };
            for (depth, context) in contexts.iter().enumerate() {
                let AsyncControlContext::Try {
                    try_id,
                    catch_binding,
                    catch_type,
                    catch_body,
                    finally_body,
                    ..
                } = context
                else {
                    continue;
                };
                let key = *try_id;
                if !recursive_groups.insert(key) {
                    continue;
                }
                let Some(sites) = collect_sites(catch_body) else {
                    continue;
                };
                groups.push(AsyncCatchAwaitGroup {
                    outer_index: site.outer_index,
                    recursive_try_depth: Some(depth),
                    recursive_try_id: Some(*try_id),
                    catch_binding: catch_binding.clone(),
                    catch_type: catch_type.clone(),
                    storage_name: format!(
                        "__tyrus_async_recursive_catch_error_{}_{}",
                        site.outer_index, try_id.start
                    ),
                    finally_body: (!block_contains_simple_async_await(finally_body))
                        .then(|| finally_body.clone())
                        .unwrap_or_default(),
                    finally_at_recovered: false,
                    sites,
                });
            }
        }
        groups
    }

    fn collect_async_finally_await_groups(
        &self,
        body: &[Stmt],
        await_sites: &[AsyncAwaitSite],
    ) -> Vec<AsyncFinallyAwaitGroup> {
        let mut groups = body
            .iter()
            .enumerate()
            .filter_map(|(outer_index, statement)| {
                let StmtKind::TryCatch {
                    finally_body: Some(finally_body),
                    ..
                } = statement.kind()
                else {
                    return None;
                };
                if !await_sites.iter().any(|site| {
                    site.outer_index == outer_index
                        && matches!(
                            site.kind,
                            AsyncAwaitKind::Try { .. }
                                | AsyncAwaitKind::IfBranch {
                                    try_context: Some(_),
                                    ..
                                }
                                | AsyncAwaitKind::IfBothBranches {
                                    try_context: Some(_),
                                    ..
                                }
                                | AsyncAwaitKind::SwitchSubject {
                                    context: Some(AsyncSwitchContext::Try { .. }),
                                    ..
                                }
                                | AsyncAwaitKind::SwitchCaseExpression {
                                    context: Some(AsyncSwitchContext::Try { .. }),
                                    ..
                                }
                                | AsyncAwaitKind::Switch {
                                    context: Some(AsyncSwitchContext::Try { .. }),
                                    ..
                                }
                        )
                }) {
                    return None;
                }
                let sites = direct_awaits_in_block(finally_body)?;
                if sites.is_empty() {
                    return None;
                }
                let sites = sites
                    .iter()
                    .enumerate()
                    .map(|(site_index, (await_index, dependency, action))| {
                        let start = site_index
                            .checked_sub(1)
                            .map(|previous| sites[previous].0 + 1)
                            .unwrap_or(0);
                        let final_in_finally = site_index + 1 == sites.len();
                        AsyncFinallyAwaitSite {
                            dependency: dependency.clone(),
                            before: finally_body[start..*await_index].to_vec(),
                            after: final_in_finally
                                .then(|| finally_body[await_index + 1..].to_vec())
                                .unwrap_or_default(),
                            action: action.clone(),
                            final_in_finally,
                        }
                    })
                    .collect();
                Some(AsyncFinallyAwaitGroup {
                    outer_index,
                    recursive_try_id: None,
                    mode_storage: format!("__tyrus_async_finally_mode_{outer_index}"),
                    failure_storage: format!("__tyrus_async_finally_failure_{outer_index}"),
                    completion: await_sites
                        .iter()
                        .any(|site| {
                            site.outer_index == outer_index
                                && matches!(
                                    site.kind,
                                    AsyncAwaitKind::SwitchSubject {
                                        context: Some(AsyncSwitchContext::Try { .. }),
                                        ..
                                    } | AsyncAwaitKind::SwitchCaseExpression {
                                        context: Some(AsyncSwitchContext::Try { .. }),
                                        ..
                                    } | AsyncAwaitKind::Switch {
                                        context: Some(AsyncSwitchContext::Try { .. }),
                                        ..
                                    }
                                )
                        })
                        .then(|| AsyncFinallyCompletionStorage {
                            mode_storage: format!(
                                "__tyrus_async_switch_finally_completion_mode_{outer_index}"
                            ),
                            throw_storage: format!(
                                "__tyrus_async_switch_finally_completion_throw_{outer_index}"
                            ),
                            return_storage: format!(
                                "__tyrus_async_switch_finally_completion_return_{outer_index}"
                            ),
                        }),
                    sites,
                })
            })
            .collect::<Vec<_>>();
        let mut recursive_groups = HashSet::new();
        for site in await_sites {
            let Some(contexts) = control_flow_contexts(site) else {
                continue;
            };
            for context in contexts {
                let AsyncControlContext::Try {
                    try_id,
                    finally_body,
                    ..
                } = context
                else {
                    continue;
                };
                if !recursive_groups.insert(*try_id) {
                    continue;
                }
                let Some(finally_sites) = direct_awaits_in_block(finally_body) else {
                    continue;
                };
                if finally_sites.is_empty() {
                    continue;
                }
                let sites = finally_sites
                    .iter()
                    .enumerate()
                    .map(|(site_index, (await_index, dependency, action))| {
                        let start = site_index
                            .checked_sub(1)
                            .map(|previous| finally_sites[previous].0 + 1)
                            .unwrap_or(0);
                        let final_in_finally = site_index + 1 == finally_sites.len();
                        AsyncFinallyAwaitSite {
                            dependency: dependency.clone(),
                            before: finally_body[start..*await_index].to_vec(),
                            after: final_in_finally
                                .then(|| finally_body[await_index + 1..].to_vec())
                                .unwrap_or_default(),
                            action: action.clone(),
                            final_in_finally,
                        }
                    })
                    .collect();
                let suffix = format!("{}_{}", site.outer_index, try_id.start);
                groups.push(AsyncFinallyAwaitGroup {
                    outer_index: site.outer_index,
                    recursive_try_id: Some(*try_id),
                    mode_storage: format!("__tyrus_async_recursive_finally_mode_{suffix}"),
                    failure_storage: format!("__tyrus_async_recursive_finally_failure_{suffix}"),
                    completion: Some(AsyncFinallyCompletionStorage {
                        mode_storage: format!(
                            "__tyrus_async_recursive_finally_completion_mode_{suffix}"
                        ),
                        throw_storage: format!(
                            "__tyrus_async_recursive_finally_completion_throw_{suffix}"
                        ),
                        return_storage: format!(
                            "__tyrus_async_recursive_finally_completion_return_{suffix}"
                        ),
                    }),
                    sites,
                });
            }
        }
        groups
    }

    #[allow(clippy::too_many_arguments)]
    /// Whether *this task* was told to stop.
    ///
    /// Deliberately not "was the promise I awaited cancelled". The two look
    /// alike at the failure site and mean opposite things. A task that was told
    /// to stop must not run its `catch`; a task that merely awaited something
    /// someone else cancelled has not been told anything, and its `catch` is
    /// the only place it can learn what happened.
    ///
    /// Conflating them makes `cancel(work, "stop"); await work;` impossible to
    /// write, and that pattern is the whole point of a cancelled promise
    /// settling only once its cleanup has run: the caller stops the work and
    /// then waits to see it finish.
    fn emit_async_cancelled_flag(
        &mut self,
        async_result: PointerValue<'ctx>,
    ) -> Result<PointerValue<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let requested = self.declare_libc_fn(
            "tyrus_promise_cancel_requested",
            &[pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let state = self
            .builder
            .build_call(requested, &[async_result.into()], "async.cancel.requested")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: cancel request query did not return a value")?
            .into_int_value();
        let cancelled = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                state,
                self.context.i32_type().const_int(1, false),
                "async.cancel.is_cancelled",
            )
            .map_err(|error| error.to_string())?;
        let slot = self.entry_alloca(self.context.bool_type(), "async.cancelled")?;
        self.builder
            .build_store(slot, cancelled)
            .map_err(|error| error.to_string())?;
        Ok(slot)
    }

    /// Open the block a catch body belongs in, which a cancellation skips.
    ///
    /// Cancellation unwinds rather than fails: it runs `finally` and leaves. A
    /// `catch` is written for the failures the program expects from its own
    /// work, and letting "you were told to stop" arrive as one of them means a
    /// handler that logs and carries on, or retries, starts fresh work on a task
    /// that is already ending. The `finally` after this join still runs, which
    /// is what releases what the task held.
    ///
    /// Returns the block to continue in once the body is done.
    fn emit_async_catch_body_entry(
        &mut self,
        poll: FunctionValue<'ctx>,
        cancelled_flag: PointerValue<'ctx>,
    ) -> Result<BasicBlock<'ctx>, String> {
        let cancelled = self
            .builder
            .build_load(
                self.context.bool_type(),
                cancelled_flag,
                "async.cancel.flag",
            )
            .map_err(|error| error.to_string())?
            .into_int_value();
        let body = self.context.append_basic_block(poll, "async.catch.body");
        let join = self.context.append_basic_block(poll, "async.catch.join");
        self.builder
            .build_conditional_branch(cancelled, join, body)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(body);
        Ok(join)
    }

    /// Leave the function once a cancelled task has finished its cleanup.
    ///
    /// A cancellation unwinds: it runs `finally` and goes. Without this the
    /// frame carries straight on into whatever follows the `try`, which is
    /// ordinary work on a task that was already told to stop. The final outcome
    /// would still be a cancellation, because settling honours the request that
    /// is already recorded, but every statement after the block would have run
    /// first, and one of them starting new work is exactly what cancelling was
    /// meant to prevent.
    fn emit_async_cancelled_exit(
        &mut self,
        poll: FunctionValue<'ctx>,
        cancelled_flag: PointerValue<'ctx>,
        async_result: PointerValue<'ctx>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let cancelled = self
            .builder
            .build_load(
                self.context.bool_type(),
                cancelled_flag,
                "async.cancel.exit",
            )
            .map_err(|error| error.to_string())?
            .into_int_value();
        let leave = self.context.append_basic_block(poll, "async.cancel.leave");
        let carry_on = self
            .context
            .append_basic_block(poll, "async.cancel.carry_on");
        self.builder
            .build_conditional_branch(cancelled, leave, carry_on)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(leave);
        // Settling honours the cancellation already recorded on this promise,
        // so this hands back the caller's own reason rather than a value.
        let fulfill = self.declare_libc_fn(
            "tyrus_promise_fulfill",
            &[pointer.into(), pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(
                fulfill,
                &[
                    async_result.into(),
                    pointer.const_null().into(),
                    pointer.const_null().into(),
                ],
                "async.cancel.settle",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_return(Some(&self.context.i32_type().const_int(1, false)))
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(carry_on);
        Ok(())
    }

    /// Close the block opened by [`Self::emit_async_catch_body_entry`].
    fn emit_async_catch_body_exit(&mut self, join: BasicBlock<'ctx>) -> Result<(), String> {
        if !self.current_block_terminated() {
            self.builder
                .build_unconditional_branch(join)
                .map_err(|error| error.to_string())?;
        }
        self.builder.position_at_end(join);
        Ok(())
    }

    fn emit_async_failure_recovery(
        &mut self,
        await_site: &AsyncAwaitSite,
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        catch_resume_blocks: &[BasicBlock<'ctx>],
        async_try_blocks: &HashMap<usize, BasicBlock<'ctx>>,
        async_if_blocks: &HashMap<usize, BasicBlock<'ctx>>,
        async_if_branch_path_blocks: &HashMap<Span, BasicBlock<'ctx>>,
        recursive_control_blocks: &HashMap<(usize, usize), AsyncRecursiveControlBlocks<'ctx>>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_result: PointerValue<'ctx>,
        dependency: PointerValue<'ctx>,
        dependency_pointer: PointerValue<'ctx>,
        promise_free: FunctionValue<'ctx>,
    ) -> Result<Option<BasicBlock<'ctx>>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let cancelled_flag = self.emit_async_cancelled_flag(async_result)?;
        if let AsyncAwaitKind::SwitchCaseExpression {
            subject_storage,
            subject_type,
            ..
        } = &await_site.kind
        {
            self.finish_async_switch_subject(poll, subject_storage, subject_type)?;
        }
        let recovered = match &await_site.kind {
            _ if control_flow_contexts(await_site).is_some_and(|contexts| {
                contexts
                    .iter()
                    .any(|context| matches!(context, AsyncControlContext::Try { .. }))
            }) =>
            {
                let contexts = control_flow_contexts(await_site)
                    .ok_or_else(|| "internal: recursive async contexts are missing".to_string())?;
                let (depth, context) = contexts
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, context)| matches!(context, AsyncControlContext::Try { .. }))
                    .ok_or_else(|| {
                        "internal: recursive async try context is missing".to_string()
                    })?;
                let AsyncControlContext::Try {
                    try_id,
                    catch_binding,
                    catch_type,
                    catch_body,
                    finally_body,
                    ..
                } = context
                else {
                    unreachable!()
                };
                let recursive_finally = finally_await_groups
                    .iter()
                    .find(|group| group.recursive_try_id == Some(*try_id));
                if let Some(group) = catch_await_groups.iter().find(|group| {
                    group.outer_index == await_site.outer_index
                        && group.recursive_try_id == Some(*try_id)
                }) {
                    let (error_slot, _) =
                        self.async_frame_slot(&group.storage_name).ok_or_else(|| {
                            "internal: recursive async catch error has no frame slot".to_string()
                        })?;
                    if !group.finally_body.is_empty() {
                        let recursive_loop_depth = contexts[..depth]
                            .iter()
                            .filter(|context| {
                                matches!(
                                    context,
                                    AsyncControlContext::While { .. }
                                        | AsyncControlContext::DoWhile { .. }
                                        | AsyncControlContext::For { .. }
                                        | AsyncControlContext::ForOf { .. }
                                )
                            })
                            .count();
                        self.finally_scopes.push(FinallyScope {
                            body: group.finally_body.clone(),
                            catches_throw: true,
                            loop_depth: self.loop_stack.len() + recursive_loop_depth,
                        });
                    }
                    self.push_scope();
                    self.emit_async_error_binding(
                        dependency,
                        &group.catch_binding,
                        &group.catch_type,
                        Some(error_slot),
                    )?;
                    self.builder
                        .build_call(promise_free, &[dependency.into()], "")
                        .unwrap();
                    self.builder
                        .build_store(dependency_pointer, pointer.const_null())
                        .unwrap();
                    for statement in &group.sites[0].before {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.pop_scope();
                    if !group.finally_body.is_empty() {
                        self.finally_scopes.pop();
                    }
                    if !self.current_block_terminated() {
                        let preceding = catch_await_groups
                            .iter()
                            .take_while(|candidate| candidate.storage_name != group.storage_name)
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let catch_state = await_sites.len() + preceding + 1;
                        self.emit_async_suspend_dependency(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            catch_state as u64,
                            &group.sites[0].dependency,
                        )?;
                    }
                    return Ok(None);
                }
                if !finally_body.is_empty() && recursive_finally.is_none() {
                    let recursive_loop_depth = contexts[..depth]
                        .iter()
                        .filter(|context| {
                            matches!(
                                context,
                                AsyncControlContext::While { .. }
                                    | AsyncControlContext::DoWhile { .. }
                                    | AsyncControlContext::For { .. }
                                    | AsyncControlContext::ForOf { .. }
                            )
                        })
                        .count();
                    self.finally_scopes.push(FinallyScope {
                        body: finally_body.clone(),
                        catches_throw: true,
                        loop_depth: self.loop_stack.len() + recursive_loop_depth,
                    });
                }
                self.push_scope();
                let error_cleanup =
                    self.emit_async_error_binding(dependency, catch_binding, catch_type, None)?;
                self.builder
                    .build_call(promise_free, &[dependency.into()], "")
                    .unwrap();
                self.builder
                    .build_store(dependency_pointer, pointer.const_null())
                    .unwrap();
                let catch_join = self.emit_async_catch_body_entry(poll, cancelled_flag)?;
                for statement in catch_body {
                    if matches!(
                        statement.kind(),
                        StmtKind::Return(_) | StmtKind::Break(_) | StmtKind::Continue
                    ) {
                        self.emit_async_error_cleanup(&error_cleanup);
                    }
                    self.emit_stmt(statement, poll)?;
                    if self.current_block_terminated() {
                        break;
                    }
                }
                self.emit_async_catch_body_exit(catch_join)?;
                if !self.current_block_terminated() {
                    self.emit_async_error_cleanup(&error_cleanup);
                }
                self.pop_scope();
                if !finally_body.is_empty() && recursive_finally.is_none() {
                    self.finally_scopes.pop();
                }
                if !self.current_block_terminated() && recursive_finally.is_none() {
                    for statement in finally_body {
                        self.emit_stmt(statement, poll)?;
                        if self.current_block_terminated() {
                            break;
                        }
                    }
                }
                // Only where the `finally` has just run inline. When it has
                // awaits of its own it runs as its own states, further down,
                // and leaving here would leave before it.
                if !self.current_block_terminated() && recursive_finally.is_none() {
                    self.emit_async_cancelled_exit(poll, cancelled_flag, async_result)?;
                }
                if !self.current_block_terminated() {
                    let AsyncRecursiveControlBlocks::Try { join } = recursive_control_blocks
                        .get(&(await_site.outer_index, depth))
                        .copied()
                        .ok_or_else(|| {
                            "internal: recursive async try recovery block is missing".to_string()
                        })?
                    else {
                        return Err(
                            "internal: recursive async try recovery block kind is invalid"
                                .to_string(),
                        );
                    };
                    if let Some(group) = recursive_finally {
                        let preceding = finally_await_groups
                            .iter()
                            .take_while(|candidate| candidate.mode_storage != group.mode_storage)
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let state = await_sites.len()
                            + catch_await_groups
                                .iter()
                                .map(|candidate| candidate.sites.len())
                                .sum::<usize>()
                            + preceding
                            + 1;
                        self.emit_async_begin_finally(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            state as u64,
                            group,
                            None,
                        )?;
                    } else {
                        self.builder.build_unconditional_branch(join).unwrap();
                    }
                }
                None
            }
            AsyncAwaitKind::Try {
                catch_binding,
                catch_type,
                catch_body,
                finally_body,
                final_in_try,
                ..
            } => {
                if let Some(group) = catch_await_groups.iter().find(|group| {
                    group.outer_index == await_site.outer_index
                        && group.recursive_try_depth.is_none()
                }) {
                    let (error_slot, _) =
                        self.async_frame_slot(&group.storage_name).ok_or_else(|| {
                            "internal: async catch error has no frame slot".to_string()
                        })?;
                    self.push_scope();
                    self.emit_async_error_binding(
                        dependency,
                        &group.catch_binding,
                        &group.catch_type,
                        Some(error_slot),
                    )?;
                    self.builder
                        .build_call(promise_free, &[dependency.into()], "")
                        .unwrap();
                    self.builder
                        .build_store(dependency_pointer, pointer.const_null())
                        .unwrap();
                    if !group.finally_body.is_empty() {
                        self.finally_scopes.push(FinallyScope {
                            body: group.finally_body.clone(),
                            catches_throw: true,
                            loop_depth: self.loop_stack.len(),
                        });
                    }
                    for statement in &group.sites[0].before {
                        self.emit_stmt(statement, poll)?;
                    }
                    if !group.finally_body.is_empty() {
                        self.finally_scopes.pop();
                    }
                    self.pop_scope();
                    if self.current_block_terminated() {
                        None
                    } else {
                        let preceding_catch_sites = catch_await_groups
                            .iter()
                            .take_while(|candidate| candidate.storage_name != group.storage_name)
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let catch_state = await_sites.len() + preceding_catch_sites + 1;
                        self.emit_async_suspend_dependency(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            catch_state as u64,
                            &group.sites[0].dependency,
                        )?;
                        None
                    }
                } else {
                    if !finally_body.is_empty() {
                        self.finally_scopes.push(FinallyScope {
                            body: finally_body.clone(),
                            catches_throw: true,
                            loop_depth: self.loop_stack.len(),
                        });
                    }
                    self.push_scope();
                    let error_cleanup =
                        self.emit_async_error_binding(dependency, catch_binding, catch_type, None)?;
                    // A direct async catch binding owns the clone materialized
                    // by `emit_async_error_binding`. If the catch rethrows that
                    // binding, transfer the clone to the next catch or rejected
                    // Promise instead of losing its ownership provenance when
                    // the block terminates.
                    let error_owned = self
                        .builder
                        .build_alloca(self.context.bool_type(), "async.catch.error.owned")
                        .unwrap();
                    self.builder
                        .build_store(error_owned, self.context.bool_type().const_int(1, false))
                        .unwrap();
                    self.catch_error_owned_slots
                        .push((catch_binding.clone(), error_owned));
                    self.builder
                        .build_call(promise_free, &[dependency.into()], "")
                        .unwrap();
                    self.builder
                        .build_store(dependency_pointer, pointer.const_null())
                        .unwrap();
                    let catch_join = self.emit_async_catch_body_entry(poll, cancelled_flag)?;
                    for statement in catch_body {
                        if matches!(statement.kind(), StmtKind::Return(_)) {
                            self.emit_async_error_cleanup(&error_cleanup);
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.emit_async_catch_body_exit(catch_join)?;
                    if !self.current_block_terminated() {
                        self.emit_async_error_cleanup(&error_cleanup);
                    }
                    self.catch_error_owned_slots.pop();
                    self.pop_scope();
                    if !finally_body.is_empty() {
                        self.finally_scopes.pop();
                    }
                    if !self.current_block_terminated() {
                        for statement in finally_body {
                            self.emit_stmt(statement, poll)?;
                        }
                    }
                    // Same reasoning as above: an awaiting `finally` runs as
                    // its own states just below.
                    if !self.current_block_terminated()
                        && !finally_await_groups
                            .iter()
                            .any(|group| group.outer_index == await_site.outer_index)
                    {
                        self.emit_async_cancelled_exit(poll, cancelled_flag, async_result)?;
                    }
                    if self.current_block_terminated() {
                        None
                    } else if let Some(finally_group) = finally_await_groups
                        .iter()
                        .find(|group| group.outer_index == await_site.outer_index)
                    {
                        let preceding = finally_await_groups
                            .iter()
                            .take_while(|candidate| {
                                candidate.mode_storage != finally_group.mode_storage
                            })
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let finally_state =
                            await_sites.len() + catch_resume_blocks.len() + preceding + 1;
                        self.emit_async_begin_finally(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            finally_state as u64,
                            finally_group,
                            None,
                        )?;
                        None
                    } else {
                        let recovered = async_try_blocks
                            .get(&await_site.outer_index)
                            .copied()
                            .ok_or_else(|| {
                                "internal: async try continuation was not initialized".to_string()
                            })?;
                        self.builder.build_unconditional_branch(recovered).unwrap();
                        final_in_try.then_some(recovered)
                    }
                }
            }
            AsyncAwaitKind::SwitchSubject {
                context:
                    Some(AsyncSwitchContext::Try {
                        catch_binding,
                        catch_type,
                        catch_body,
                        finally_body,
                        ..
                    }),
                ..
            }
            | AsyncAwaitKind::SwitchCaseExpression {
                context:
                    Some(AsyncSwitchContext::Try {
                        catch_binding,
                        catch_type,
                        catch_body,
                        finally_body,
                        ..
                    }),
                ..
            }
            | AsyncAwaitKind::Switch {
                context:
                    Some(AsyncSwitchContext::Try {
                        catch_binding,
                        catch_type,
                        catch_body,
                        finally_body,
                        ..
                    }),
                ..
            } => {
                if let Some(group) = catch_await_groups.iter().find(|group| {
                    group.outer_index == await_site.outer_index
                        && group.recursive_try_depth.is_none()
                }) {
                    let (error_slot, _) =
                        self.async_frame_slot(&group.storage_name).ok_or_else(|| {
                            "internal: async switch catch error has no frame slot".to_string()
                        })?;
                    self.push_scope();
                    self.emit_async_error_binding(
                        dependency,
                        &group.catch_binding,
                        &group.catch_type,
                        Some(error_slot),
                    )?;
                    self.builder
                        .build_call(promise_free, &[dependency.into()], "")
                        .unwrap();
                    self.builder
                        .build_store(dependency_pointer, pointer.const_null())
                        .unwrap();
                    if !group.finally_body.is_empty() {
                        self.finally_scopes.push(FinallyScope {
                            body: group.finally_body.clone(),
                            catches_throw: true,
                            loop_depth: self.loop_stack.len(),
                        });
                    }
                    for statement in &group.sites[0].before {
                        self.emit_stmt(statement, poll)?;
                    }
                    if !group.finally_body.is_empty() {
                        self.finally_scopes.pop();
                    }
                    self.pop_scope();
                    if self.current_block_terminated() {
                        None
                    } else {
                        let preceding_catch_sites = catch_await_groups
                            .iter()
                            .take_while(|candidate| candidate.storage_name != group.storage_name)
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let catch_state = await_sites.len() + preceding_catch_sites + 1;
                        self.emit_async_suspend_dependency(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            catch_state as u64,
                            &group.sites[0].dependency,
                        )?;
                        None
                    }
                } else {
                    if !finally_body.is_empty() {
                        self.finally_scopes.push(FinallyScope {
                            body: finally_body.clone(),
                            catches_throw: true,
                            loop_depth: self.loop_stack.len(),
                        });
                    }
                    self.push_scope();
                    let error_cleanup =
                        self.emit_async_error_binding(dependency, catch_binding, catch_type, None)?;
                    self.builder
                        .build_call(promise_free, &[dependency.into()], "")
                        .unwrap();
                    self.builder
                        .build_store(dependency_pointer, pointer.const_null())
                        .unwrap();
                    let catch_join = self.emit_async_catch_body_entry(poll, cancelled_flag)?;
                    for statement in catch_body {
                        if matches!(statement.kind(), StmtKind::Return(_)) {
                            self.emit_async_error_cleanup(&error_cleanup);
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.emit_async_catch_body_exit(catch_join)?;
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
                    if !self.current_block_terminated() {
                        self.emit_async_cancelled_exit(poll, cancelled_flag, async_result)?;
                    }
                    if !self.current_block_terminated() {
                        let join = async_try_blocks
                            .get(&await_site.outer_index)
                            .copied()
                            .ok_or_else(|| {
                                "internal: nested async switch try continuation is missing"
                                    .to_string()
                            })?;
                        self.builder.build_unconditional_branch(join).unwrap();
                    }
                    None
                }
            }
            AsyncAwaitKind::IfBranch {
                try_context: Some(context),
                ..
            }
            | AsyncAwaitKind::IfBothBranches {
                try_context: Some(context),
                ..
            } => {
                if let Some(group) = catch_await_groups.iter().find(|group| {
                    group.outer_index == await_site.outer_index
                        && group.recursive_try_depth.is_none()
                }) {
                    let (error_slot, _) =
                        self.async_frame_slot(&group.storage_name).ok_or_else(|| {
                            "internal: async catch error has no frame slot".to_string()
                        })?;
                    self.push_scope();
                    self.emit_async_error_binding(
                        dependency,
                        &group.catch_binding,
                        &group.catch_type,
                        Some(error_slot),
                    )?;
                    self.builder
                        .build_call(promise_free, &[dependency.into()], "")
                        .unwrap();
                    self.builder
                        .build_store(dependency_pointer, pointer.const_null())
                        .unwrap();
                    if !group.finally_body.is_empty() {
                        self.finally_scopes.push(FinallyScope {
                            body: group.finally_body.clone(),
                            catches_throw: true,
                            loop_depth: self.loop_stack.len(),
                        });
                    }
                    for statement in &group.sites[0].before {
                        self.emit_stmt(statement, poll)?;
                    }
                    if !group.finally_body.is_empty() {
                        self.finally_scopes.pop();
                    }
                    self.pop_scope();
                    if !self.current_block_terminated() {
                        let preceding = catch_await_groups
                            .iter()
                            .take_while(|candidate| candidate.storage_name != group.storage_name)
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let catch_state = await_sites.len() + preceding + 1;
                        self.emit_async_suspend_dependency(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            catch_state as u64,
                            &group.sites[0].dependency,
                        )?;
                    }
                    return Ok(None);
                }
                // The suspending `if` sits inside a `try`: recover into the local
                // catch, then converge at the if's join block, where the finally
                // (if any) runs exactly once for every path through the try.
                if !context.finally_body.is_empty() {
                    self.finally_scopes.push(FinallyScope {
                        body: context.finally_body.clone(),
                        catches_throw: true,
                        loop_depth: self.loop_stack.len(),
                    });
                }
                self.push_scope();
                let error_cleanup = self.emit_async_error_binding(
                    dependency,
                    &context.catch_binding,
                    &context.catch_type,
                    None,
                )?;
                self.builder
                    .build_call(promise_free, &[dependency.into()], "")
                    .unwrap();
                self.builder
                    .build_store(dependency_pointer, pointer.const_null())
                    .unwrap();
                for statement in &context.catch_body {
                    if matches!(statement.kind(), StmtKind::Return(_)) {
                        self.emit_async_error_cleanup(&error_cleanup);
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if !self.current_block_terminated() {
                    self.emit_async_error_cleanup(&error_cleanup);
                }
                self.pop_scope();
                if !context.finally_body.is_empty() {
                    self.finally_scopes.pop();
                }
                if !self.current_block_terminated() {
                    let join = match &await_site.kind {
                        AsyncAwaitKind::IfBothBranches { if_id, .. } => {
                            async_if_branch_path_blocks.get(if_id).copied()
                        }
                        _ => async_if_blocks.get(&await_site.outer_index).copied(),
                    }
                    .ok_or_else(|| {
                        "internal: async if continuation was not initialized".to_string()
                    })?;
                    self.builder.build_unconditional_branch(join).unwrap();
                }
                None
            }
            AsyncAwaitKind::Direct { .. }
            | AsyncAwaitKind::Binding { .. }
            | AsyncAwaitKind::Assignment { .. }
            | AsyncAwaitKind::IfCondition { .. }
            | AsyncAwaitKind::WhileCondition { .. }
            | AsyncAwaitKind::WhileBody { .. }
            | AsyncAwaitKind::DoWhileCondition { .. }
            | AsyncAwaitKind::DoWhileBody { .. }
            | AsyncAwaitKind::ForCondition { .. }
            | AsyncAwaitKind::ForBody { .. }
            | AsyncAwaitKind::ForOfBody { .. }
            | AsyncAwaitKind::ControlFlow { .. }
            | AsyncAwaitKind::FinallyCompletion { .. }
            | AsyncAwaitKind::IfBranch { .. }
            | AsyncAwaitKind::IfBothBranches { .. }
            | AsyncAwaitKind::SwitchSubject { .. }
            | AsyncAwaitKind::SwitchCaseExpression { .. }
            | AsyncAwaitKind::Switch { .. }
            | AsyncAwaitKind::Expression { .. } => {
                let propagate = self.declare_libc_fn(
                    "tyrus_promise_propagate_failure",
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
        Ok(recovered)
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_resume_segment(
        &mut self,
        segment_index: usize,
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        catch_resume_blocks: &[BasicBlock<'ctx>],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_result: PointerValue<'ctx>,
        payload_type: &Type,
        async_expression_slots: &HashMap<Span, PointerValue<'ctx>>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<AsyncSegmentFlow, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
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
            "tyrus_promise_state",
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
        let promise_free = self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
        let recovered = self.emit_async_failure_recovery(
            await_site,
            await_sites,
            catch_await_groups,
            finally_await_groups,
            catch_resume_blocks,
            &blocks.try_blocks,
            &blocks.if_blocks,
            &blocks.if_branch_path_blocks,
            &blocks.recursive_control_blocks,
            poll,
            frame_type,
            frame,
            state_pointer,
            async_result,
            dependency,
            dependency_pointer,
            promise_free,
        )?;
        self.builder.position_at_end(fulfilled);
        let mut switch_context_control = false;
        if let AsyncAwaitKind::Switch {
            switch_id,
            previous,
            before,
            ..
        } = &await_site.kind
        {
            switch_context_control =
                self.push_async_switch_context_control(await_site.outer_index, *switch_id, blocks);
            let end = blocks
                .switch_blocks
                .get(switch_id)
                .map(|switch| switch.end)
                .ok_or_else(|| {
                    "internal: async switch continuation was not initialized".to_string()
                })?;
            self.push_break_target(end);
            self.push_scope();
            self.bind_async_switch_previous_locals(previous);
            self.bind_async_switch_previous_locals(before);
        }
        let returns_awaited = matches!(await_site.kind, AsyncAwaitKind::Direct { returns: true });
        let binding_type = match &await_site.kind {
            AsyncAwaitKind::Binding { ty, .. } => Some(self.resolve_type(ty)),
            AsyncAwaitKind::Assignment { name } => self
                .async_frame_slot(name)
                .map(|(_, ty)| self.resolve_type(&ty)),
            AsyncAwaitKind::Expression { ty, .. } => Some(self.resolve_type(ty)),
            AsyncAwaitKind::SwitchSubject { subject_type, .. } => {
                Some(self.resolve_type(subject_type))
            }
            AsyncAwaitKind::SwitchCaseExpression { payload_type, .. } => {
                Some(self.resolve_type(payload_type))
            }
            // A condition that *is* the `await` resumes with the boolean it
            // tests; one that awaits inside a larger expression resumes with
            // the payload that expression reads.
            AsyncAwaitKind::WhileCondition { condition, .. }
            | AsyncAwaitKind::DoWhileCondition { condition, .. }
            | AsyncAwaitKind::ForCondition { condition, .. }
            | AsyncAwaitKind::IfCondition { condition, .. } => Some(
                condition
                    .as_ref()
                    .map(|condition| condition.payload.clone())
                    .unwrap_or(Type::Bool),
            ),
            AsyncAwaitKind::WhileBody { action, .. }
            | AsyncAwaitKind::DoWhileBody { action, .. }
            | AsyncAwaitKind::ForBody { action, .. }
            | AsyncAwaitKind::ForOfBody { action, .. }
            | AsyncAwaitKind::ControlFlow { action, .. }
            | AsyncAwaitKind::FinallyCompletion { action, .. }
            | AsyncAwaitKind::IfBranch { action, .. }
            | AsyncAwaitKind::Switch { action, .. }
            | AsyncAwaitKind::Try { action, .. } => match action {
                AsyncNestedAwaitAction::Discard => None,
                AsyncNestedAwaitAction::Binding { ty, .. } if !matches!(ty, Type::Infer) => {
                    Some(self.resolve_type(ty))
                }
                AsyncNestedAwaitAction::Binding { .. } => self
                    .expr_type_hint(&await_site.dependency)
                    .and_then(|promise| {
                        promise_payload_type(transparent_codegen_type(&promise)).cloned()
                    })
                    .map(|ty| self.resolve_type(&ty)),
                AsyncNestedAwaitAction::Assignment { name } => self
                    .async_frame_slot(name)
                    .map(|(_, ty)| self.resolve_type(&ty)),
            },
            AsyncAwaitKind::IfBothBranches { action, .. } => match action {
                AsyncNestedAwaitAction::Discard => None,
                AsyncNestedAwaitAction::Binding { ty, .. } if !matches!(ty, Type::Infer) => {
                    Some(self.resolve_type(ty))
                }
                AsyncNestedAwaitAction::Binding { .. } => self
                    .expr_type_hint(&await_site.dependency)
                    .and_then(|promise| {
                        promise_payload_type(transparent_codegen_type(&promise)).cloned()
                    })
                    .map(|ty| self.resolve_type(&ty)),
                AsyncNestedAwaitAction::Assignment { name } => self
                    .async_frame_slot(name)
                    .map(|(_, ty)| self.resolve_type(&ty)),
            },
            _ => None,
        };
        let await_ready = self.declare_libc_fn(
            if (returns_awaited && !matches!(payload_type, Type::Void)) || binding_type.is_some() {
                "tyrus_promise_take_value"
            } else {
                "tyrus_promise_await"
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
            // The promise box holds a `T`, which is not always the type of
            // the binding that receives it: `const s: string? = await p;`
            // widens `string` into an optional. Reading the box with the
            // binding's layout would reinterpret the bytes.
            let payload_type = self
                .expr_type_hint(&await_site.dependency)
                .and_then(|promise| {
                    promise_payload_type(transparent_codegen_type(&promise)).cloned()
                })
                .map(|ty| self.resolve_type(&ty))
                .unwrap_or_else(|| binding_type.clone());
            let value = self
                .builder
                .build_load(
                    self.llvm_type(&payload_type),
                    awaited_payload,
                    "async.await.binding.payload",
                )
                .unwrap();
            let optional_inner = match transparent_codegen_type(&binding_type) {
                Type::Optional(inner)
                    if !matches!(transparent_codegen_type(&payload_type), Type::Optional(_)) =>
                {
                    Some(self.resolve_type(inner))
                }
                _ => None,
            };
            let value = if let Some(inner) = optional_inner {
                let converted = if inner == payload_type {
                    value
                } else {
                    self.coerce_value_with_source(
                        &await_site.dependency,
                        value,
                        Some(&payload_type),
                        &inner,
                    )?
                };
                self.emit_optional_box(converted, &inner)?.into()
            } else if payload_type == binding_type {
                value
            } else {
                self.coerce_value_with_source(
                    &await_site.dependency,
                    value,
                    Some(&payload_type),
                    &binding_type,
                )?
            };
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
            let nested_action = match &await_site.kind {
                AsyncAwaitKind::WhileBody { action, .. }
                | AsyncAwaitKind::DoWhileBody { action, .. }
                | AsyncAwaitKind::ForBody { action, .. }
                | AsyncAwaitKind::ForOfBody { action, .. }
                | AsyncAwaitKind::ControlFlow { action, .. }
                | AsyncAwaitKind::FinallyCompletion { action, .. }
                | AsyncAwaitKind::IfBranch { action, .. }
                | AsyncAwaitKind::IfBothBranches { action, .. }
                | AsyncAwaitKind::Switch { action, .. }
                | AsyncAwaitKind::Try { action, .. } => Some(action.clone()),
                _ => None,
            };
            if let Some(action) = nested_action.as_ref() {
                self.store_async_nested_await_action(poll, action, value, &binding_type)?;
            }
            match &await_site.kind {
                AsyncAwaitKind::Binding { name, .. } => {
                    let (slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                        format!("internal: async binding `{name}` has no frame slot")
                    })?;
                    self.clear_async_frame_local_before_store(poll, name, slot, &binding_type)?;
                    self.builder.build_store(slot, value).unwrap();
                    self.mark_async_frame_value_initialized(name, true);
                    self.store_var(name, slot, binding_type);
                }
                AsyncAwaitKind::Assignment { name } => {
                    let (slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                        format!("internal: async assignment `{name}` has no frame slot")
                    })?;
                    self.clear_async_frame_local_before_store(poll, name, slot, &binding_type)?;
                    self.builder.build_store(slot, value).unwrap();
                    self.mark_async_frame_value_initialized(name, true);
                    if let Some(ownership) = self.async_frame_string_ownership(name) {
                        self.builder
                            .build_store(ownership, self.context.bool_type().const_int(1, false))
                            .unwrap();
                    }
                    if let Some(ownership) = self.async_frame_string_array_ownership(name) {
                        self.builder
                            .build_store(ownership, self.context.i8_type().const_int(2, false))
                            .unwrap();
                    }
                    self.store_var(name, slot, binding_type);
                }
                AsyncAwaitKind::SwitchSubject {
                    switch_id,
                    cases,
                    default,
                    default_index,
                    subject_type,
                    subject_storage,
                    context,
                } => {
                    if let Some(subject_storage) = subject_storage {
                        self.store_async_switch_subject(
                            poll,
                            subject_storage,
                            subject_type,
                            value,
                            true,
                            false,
                        )?;
                        self.emit_async_switch_case_dispatch(
                            await_site.outer_index,
                            *switch_id,
                            subject_type,
                            subject_storage,
                            cases,
                            default,
                            *default_index,
                            0,
                            await_sites,
                            blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_expression_slots,
                            async_for_of_slots,
                        )?;
                        return Ok(AsyncSegmentFlow::SkipRest);
                    }
                    let has_clause_suspension = await_sites.iter().any(|site| {
                        site.outer_index == await_site.outer_index
                            && matches!(site.kind, AsyncAwaitKind::Switch { switch_id: candidate, .. } if candidate == *switch_id)
                    });
                    self.emit_async_switch_dispatch_value(
                        await_site.outer_index,
                        *switch_id,
                        subject_type,
                        value,
                        !subject_type.is_copy(),
                        cases,
                        default,
                        *default_index,
                        await_sites,
                        blocks,
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        async_for_of_slots,
                    )?;
                    if has_clause_suspension {
                        return Ok(AsyncSegmentFlow::SkipRest);
                    }
                    self.finish_async_switch_context(
                        await_site.outer_index,
                        *switch_id,
                        context.as_ref(),
                        await_sites,
                        catch_await_groups,
                        finally_await_groups,
                        blocks,
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        async_for_of_slots,
                    )?;
                }
                AsyncAwaitKind::SwitchCaseExpression {
                    switch_id,
                    cases,
                    default,
                    default_index,
                    subject_type,
                    subject_storage,
                    case_index,
                    span,
                    payload_type,
                    prefixes,
                    guard,
                    final_in_case_expression,
                    context,
                    ..
                } => {
                    self.emit_async_switch_case_resume(
                        await_site.outer_index,
                        *switch_id,
                        subject_type,
                        subject_storage,
                        cases,
                        default,
                        *default_index,
                        *case_index,
                        *span,
                        payload_type,
                        prefixes,
                        guard.as_ref(),
                        *final_in_case_expression,
                        value,
                        await_sites,
                        blocks,
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        async_expression_slots,
                        async_for_of_slots,
                    )?;
                    let future_suspension = !final_in_case_expression
                        || await_sites.iter().any(|site| {
                            site.outer_index == await_site.outer_index
                                && match site.kind {
                                    AsyncAwaitKind::SwitchCaseExpression {
                                        case_index: candidate,
                                        switch_id: candidate_switch,
                                        ..
                                    } => candidate_switch == *switch_id && candidate > *case_index,
                                    AsyncAwaitKind::Switch {
                                        switch_id: candidate,
                                        ..
                                    } => candidate == *switch_id,
                                    _ => false,
                                }
                        });
                    if future_suspension {
                        return Ok(AsyncSegmentFlow::SkipRest);
                    }
                    let end = blocks
                        .switch_blocks
                        .get(switch_id)
                        .map(|switch| switch.end)
                        .ok_or_else(|| {
                            "internal: async switch continuation was not initialized".to_string()
                        })?;
                    self.builder.position_at_end(end);
                    self.finish_async_switch_context(
                        await_site.outer_index,
                        *switch_id,
                        context.as_ref(),
                        await_sites,
                        catch_await_groups,
                        finally_await_groups,
                        blocks,
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        async_for_of_slots,
                    )?;
                }
                AsyncAwaitKind::IfCondition {
                    then_block,
                    else_block,
                    condition,
                } => {
                    let tested = self.emit_async_loop_condition(condition.as_ref(), value)?;
                    let selected = self.context.append_basic_block(poll, "async.if.selected");
                    let alternative = self
                        .context
                        .append_basic_block(poll, "async.if.alternative");
                    let after = self.context.append_basic_block(poll, "async.if.after");
                    self.builder
                        .build_conditional_branch(tested, selected, alternative)
                        .unwrap();
                    for (block, statements) in [(selected, then_block), (alternative, else_block)] {
                        self.builder.position_at_end(block);
                        self.push_scope();
                        for statement in statements {
                            if self.current_block_terminated() {
                                break;
                            }
                            self.emit_stmt(statement, poll)?;
                        }
                        self.pop_scope();
                        if !self.current_block_terminated() {
                            self.builder.build_unconditional_branch(after).unwrap();
                        }
                    }
                    self.builder.position_at_end(after);
                }
                AsyncAwaitKind::WhileCondition { body, condition } => {
                    let tested = self.emit_async_loop_condition(condition.as_ref(), value)?;
                    let loop_body = self.context.append_basic_block(poll, "async.while.body");
                    let schedule = self
                        .context
                        .append_basic_block(poll, "async.while.schedule");
                    let after = condition
                        .as_ref()
                        .filter(|condition| condition.guard.is_some())
                        .and_then(|_| {
                            blocks
                                .expression_guard_blocks
                                .get(&(segment_index - 1))
                                .copied()
                        })
                        .unwrap_or_else(|| {
                            self.context.append_basic_block(poll, "async.while.after")
                        });
                    self.builder
                        .build_conditional_branch(tested, loop_body, after)
                        .unwrap();
                    self.builder.position_at_end(loop_body);
                    self.push_loop_control(schedule, after);
                    for statement in body {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.pop_loop_control();
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(schedule).unwrap();
                    }
                    self.builder.position_at_end(schedule);
                    if let Some(guard) = condition
                        .as_ref()
                        .and_then(|condition| condition.guard.as_ref())
                    {
                        let reschedule = self
                            .context
                            .append_basic_block(poll, "async.while.guard.schedule");
                        let guard = self.emit_condition_value(guard)?;
                        self.builder
                            .build_conditional_branch(guard, reschedule, after)
                            .unwrap();
                        self.builder.position_at_end(reschedule);
                    }
                    self.emit_async_suspend_dependency(
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        segment_index as u64,
                        &await_site.dependency,
                    )?;
                    self.builder.position_at_end(after);
                }
                AsyncAwaitKind::DoWhileCondition { condition, .. } => {
                    let condition = self.emit_async_loop_condition(condition.as_ref(), value)?;
                    let (loop_body, _, after) = blocks
                        .loop_blocks
                        .get(&(segment_index - 1))
                        .copied()
                        .ok_or_else(|| {
                            "internal: async do/while blocks were not initialized".to_string()
                        })?;
                    self.builder
                        .build_conditional_branch(condition, loop_body, after)
                        .unwrap();
                    self.builder.position_at_end(after);
                }
                AsyncAwaitKind::ForCondition {
                    update,
                    body,
                    condition,
                    ..
                } => {
                    let condition = self.emit_async_loop_condition(condition.as_ref(), value)?;
                    let (loop_body, update_block, schedule, after) = blocks
                        .for_blocks
                        .get(&(segment_index - 1))
                        .copied()
                        .ok_or_else(|| {
                            "internal: async for blocks were not initialized".to_string()
                        })?;
                    self.builder
                        .build_conditional_branch(condition, loop_body, after)
                        .unwrap();
                    self.builder.position_at_end(loop_body);
                    self.push_scope();
                    self.push_loop_control(update_block, after);
                    for statement in body {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.pop_loop_control();
                    if !self.current_block_terminated() {
                        self.builder
                            .build_unconditional_branch(update_block)
                            .unwrap();
                    }
                    self.builder.position_at_end(update_block);
                    self.emit_stmt(update, poll)?;
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(schedule).unwrap();
                    }
                    self.builder.position_at_end(after);
                    self.pop_scope();
                }
                AsyncAwaitKind::Expression {
                    statement,
                    span,
                    guard,
                    final_in_statement,
                    ..
                } => {
                    let slot = *async_expression_slots.get(span).ok_or_else(|| {
                        "internal: async expression payload has no frame slot".to_string()
                    })?;
                    self.builder.build_store(slot, value).unwrap();
                    self.async_await_values
                        .last_mut()
                        .unwrap()
                        .insert(*span, (slot, binding_type));
                    if *final_in_statement {
                        self.emit_stmt(statement, poll)?;
                        if let Some(expression) = simple_async_statement_expression(statement) {
                            let mut awaits = Vec::new();
                            collect_await_expressions(expression, &mut awaits);
                            for awaited in awaits {
                                if let Some((slot, ty)) = self
                                    .async_await_values
                                    .last()
                                    .and_then(|values| values.get(&awaited.span))
                                    .cloned()
                                {
                                    if !ty.is_copy() && !self.current_block_terminated() {
                                        self.emit_async_drop_value_in_place(poll, slot, &ty)?;
                                        self.mark_async_frame_slot_uninitialized(slot);
                                        self.builder
                                            .build_store(slot, self.llvm_type(&ty).const_zero())
                                            .unwrap();
                                    }
                                }
                                self.async_await_values
                                    .last_mut()
                                    .unwrap()
                                    .remove(&awaited.span);
                            }
                        }
                        if guard.is_some() {
                            let join = blocks.expression_guard_blocks
                                            .get(&(segment_index - 1))
                                            .copied()
                                            .ok_or_else(|| {
                                                "internal: guarded async expression continuation was not initialized"
                                                    .to_string()
                                            })?;
                            if !self.current_block_terminated() {
                                self.builder.build_unconditional_branch(join).unwrap();
                            }
                            self.builder.position_at_end(join);
                        }
                    }
                }
                // The resumed value was already stored by the action above.
                AsyncAwaitKind::WhileBody { .. }
                | AsyncAwaitKind::DoWhileBody { .. }
                | AsyncAwaitKind::ForBody { .. }
                | AsyncAwaitKind::ForOfBody { .. }
                | AsyncAwaitKind::ControlFlow { .. }
                | AsyncAwaitKind::FinallyCompletion { .. }
                | AsyncAwaitKind::IfBranch { .. }
                | AsyncAwaitKind::IfBothBranches { .. }
                | AsyncAwaitKind::Switch { .. }
                | AsyncAwaitKind::Try { .. } => {}
                kind => {
                    return Err(format!(
                        "internal: async continuation for `{}` reached the nested-action path",
                        async_await_kind_name(kind)
                    ));
                }
            }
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
                        self.llvm_type(payload_type),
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
                self.emit_async_transferred_value_ready(async_result, value, payload_type);
            }
            return Ok(AsyncSegmentFlow::SkipRest);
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
            catch_binding,
            catch_type,
            catch_body,
            finally_body,
            final_in_try,
            ..
        } = &await_site.kind
        {
            if *final_in_try {
                // The stretch after the suspension runs on this poll call, so
                // it gets a jump target of its own, exactly like the stretch
                // before it. Without one, a throw here walked past a `catch`
                // written directly around it.
                let synchronous_catch =
                    self.emit_async_synchronous_catch_entry(await_site, catch_await_groups, poll)?;
                if !finally_body.is_empty() {
                    self.finally_scopes.push(FinallyScope {
                        body: finally_body.clone(),
                        catches_throw: true,
                        loop_depth: self.loop_stack.len(),
                    });
                }
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if !finally_body.is_empty() {
                    self.finally_scopes.pop();
                }
                if let Some(entry) = &synchronous_catch {
                    self.end_async_synchronous_catch_stretch(entry);
                }
                if !self.current_block_terminated() {
                    for statement in finally_body {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                }
                let pending_handler = synchronous_catch.map(|entry| {
                    (
                        entry,
                        catch_binding.clone(),
                        catch_type.clone(),
                        catch_body.clone(),
                        finally_body.clone(),
                    )
                });
                // The merge block exists as soon as the try has a suspension,
                // so the success path always joins it — including when the
                // catch ends in `return` and nothing else branches there.
                // Skipping it would leave the block empty and unterminated.
                if let Some(recovered) = blocks
                    .try_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .or(recovered)
                {
                    if !self.current_block_terminated() {
                        if let Some(finally_group) = finally_await_groups
                            .iter()
                            .find(|group| group.outer_index == await_site.outer_index)
                        {
                            let preceding = finally_await_groups
                                .iter()
                                .take_while(|candidate| {
                                    candidate.mode_storage != finally_group.mode_storage
                                })
                                .map(|candidate| candidate.sites.len())
                                .sum::<usize>();
                            let finally_state =
                                await_sites.len() + catch_resume_blocks.len() + preceding + 1;
                            self.emit_async_begin_finally(
                                poll,
                                frame_type,
                                frame,
                                state_pointer,
                                finally_state as u64,
                                finally_group,
                                None,
                            )?;
                        } else {
                            self.builder.build_unconditional_branch(recovered).unwrap();
                        }
                    }
                    if let Some((entry, binding, ty, body, finally)) = &pending_handler {
                        self.emit_async_synchronous_catch_handler(
                            entry,
                            binding,
                            ty,
                            body,
                            finally,
                            await_site.outer_index,
                            blocks,
                            poll,
                        )?;
                    }
                    self.builder.position_at_end(recovered);
                }
            }
        }
        if let AsyncAwaitKind::ControlFlow {
            contexts,
            after,
            exit_depth,
            ..
        } = &await_site.kind
        {
            self.emit_recursive_control_statements(
                after,
                await_site.outer_index,
                contexts,
                blocks,
                poll,
            )?;
            self.finish_recursive_control_path_to(
                await_site.outer_index,
                contexts,
                *exit_depth,
                await_sites,
                catch_await_groups,
                finally_await_groups,
                blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_for_of_slots,
            )?;
        }
        if let AsyncAwaitKind::FinallyCompletion {
            contexts,
            exit_depth,
            after,
            mode_storage,
            throw_storage,
            return_storage,
            final_in_finally,
            ..
        } = &await_site.kind
        {
            if *final_in_finally {
                self.emit_recursive_control_statements(
                    after,
                    await_site.outer_index,
                    contexts,
                    blocks,
                    poll,
                )?;
                if !self.current_block_terminated() {
                    let completion = blocks
                        .finally_completion_blocks
                        .get(mode_storage)
                        .copied()
                        .ok_or_else(|| {
                            "internal: async finally completion blocks are missing".to_string()
                        })?;
                    let (mode_slot, _) = self.async_frame_slot(mode_storage).ok_or_else(|| {
                        "internal: async finally completion mode has no frame slot".to_string()
                    })?;
                    let mode = self
                        .builder
                        .build_load(
                            self.context.i32_type(),
                            mode_slot,
                            "async.finally.completion",
                        )
                        .unwrap()
                        .into_int_value();
                    let return_block = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.return");
                    let transfer_block = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.transfer");
                    let is_return = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::EQ,
                            mode,
                            self.context.i32_type().const_int(2, false),
                            "async.finally.completion.is_return",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(is_return, return_block, transfer_block)
                        .unwrap();
                    self.builder.position_at_end(return_block);
                    if let Some(return_storage) = return_storage {
                        let (return_slot, return_type) =
                            self.async_frame_slot(return_storage).ok_or_else(|| {
                                "internal: async finally return value has no frame slot".to_string()
                            })?;
                        let return_type = self.resolve_type(&return_type);
                        let value = self
                            .builder
                            .build_load(
                                self.llvm_type(&return_type),
                                return_slot,
                                "async.finally.return.value",
                            )
                            .unwrap();
                        self.builder
                            .build_store(return_slot, self.llvm_type(&return_type).const_zero())
                            .unwrap();
                        self.mark_async_frame_value_initialized(return_storage, false);
                        self.emit_async_transferred_value_ready(async_result, value, &return_type);
                    } else {
                        self.emit_async_void_ready(async_result);
                    }
                    self.builder.position_at_end(transfer_block);
                    let break_dispatch = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.break");
                    let continue_dispatch = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.continue");
                    let throw_dispatch = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.throw");
                    let is_break = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::EQ,
                            mode,
                            self.context.i32_type().const_int(3, false),
                            "async.finally.completion.is_break",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(is_break, break_dispatch, continue_dispatch)
                        .unwrap();
                    self.builder.position_at_end(break_dispatch);
                    self.builder
                        .build_unconditional_branch(
                            completion.break_target.unwrap_or(completion.normal),
                        )
                        .unwrap();
                    self.builder.position_at_end(continue_dispatch);
                    let is_continue = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::EQ,
                            mode,
                            self.context.i32_type().const_int(4, false),
                            "async.finally.completion.is_continue",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(
                            is_continue,
                            completion.continue_target.unwrap_or(completion.normal),
                            throw_dispatch,
                        )
                        .unwrap();
                    self.builder.position_at_end(throw_dispatch);
                    let is_throw = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::EQ,
                            mode,
                            self.context.i32_type().const_int(5, false),
                            "async.finally.completion.is_throw",
                        )
                        .unwrap();
                    let throw_value = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.throw.value");
                    self.builder
                        .build_conditional_branch(is_throw, throw_value, completion.normal)
                        .unwrap();
                    self.builder.position_at_end(throw_value);
                    let (throw_slot, _) =
                        self.async_frame_slot(throw_storage).ok_or_else(|| {
                            "internal: async finally throw value has no frame slot".to_string()
                        })?;
                    let message = self
                        .builder
                        .build_load(
                            self.string_abi_type(),
                            throw_slot,
                            "async.finally.throw.value",
                        )
                        .unwrap();
                    let reject = self.declare_libc_fn(
                        "tyrus_promise_reject_pending",
                        &[pointer.into(), self.string_abi_type()],
                        Some(self.context.i32_type().into()),
                    );
                    self.builder
                        .build_call(
                            reject,
                            &[async_result.into(), message.into()],
                            "async.finally.throw.reject",
                        )
                        .unwrap();
                    self.emit_string_release(message.into_struct_value())?;
                    self.builder
                        .build_store(throw_slot, self.null_string())
                        .unwrap();
                    self.mark_async_frame_value_initialized(throw_storage, false);
                    self.builder
                        .build_return(Some(&self.context.i32_type().const_int(1, false)))
                        .unwrap();
                    self.builder.position_at_end(completion.normal);
                    if *exit_depth < contexts.len() {
                        self.finish_recursive_control_path_to(
                            await_site.outer_index,
                            contexts,
                            *exit_depth,
                            await_sites,
                            catch_await_groups,
                            finally_await_groups,
                            blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_for_of_slots,
                        )?;
                    }
                } else {
                    let completion = blocks
                        .finally_completion_blocks
                        .get(mode_storage)
                        .copied()
                        .ok_or_else(|| {
                            "internal: async finally completion blocks are missing".to_string()
                        })?;
                    self.builder.position_at_end(completion.normal);
                    self.builder.build_unreachable().unwrap();
                }
            }
        }
        if let AsyncAwaitKind::IfBranch {
            after,
            final_in_branch,
            try_context,
            control_context,
            ..
        } = &await_site.kind
        {
            if *final_in_branch {
                let join = blocks
                    .if_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async if continuation was not initialized".to_string()
                    })?;
                if control_context.is_some() {
                    let (_, condition, _, loop_after) = blocks
                        .control_body_blocks
                        .get(&await_site.outer_index)
                        .copied()
                        .ok_or_else(|| {
                            "internal: async nested control continuation was not initialized"
                                .to_string()
                        })?;
                    self.push_loop_control(condition, loop_after);
                }
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if control_context.is_some() {
                    self.pop_loop_control();
                }
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(join).unwrap();
                }
                self.builder.position_at_end(join);
                if let Some(context) = control_context {
                    let (loop_body, continue_target, condition_block, loop_after) = blocks
                        .control_body_blocks
                        .get(&await_site.outer_index)
                        .copied()
                        .ok_or_else(|| {
                            "internal: async nested control continuation was not initialized"
                                .to_string()
                        })?;
                    self.push_loop_control(continue_target, loop_after);
                    let after = match context {
                        AsyncControlContext::While { after, .. }
                        | AsyncControlContext::DoWhile { after, .. }
                        | AsyncControlContext::For { after, .. }
                        | AsyncControlContext::ForOf { after, .. } => after,
                        AsyncControlContext::Block { .. }
                        | AsyncControlContext::If { .. }
                        | AsyncControlContext::Try { .. } => {
                            unreachable!(
                                "legacy async control context cannot contain blocks or ifs"
                            )
                        }
                    };
                    self.bind_async_frame_locals();
                    for statement in after {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.pop_loop_control();
                    if !self.current_block_terminated() {
                        self.builder
                            .build_unconditional_branch(continue_target)
                            .unwrap();
                    }
                    self.bind_async_frame_locals();
                    match context {
                        AsyncControlContext::While { .. } => {}
                        AsyncControlContext::DoWhile { condition, .. } => {
                            self.builder.position_at_end(continue_target);
                            let value = self.emit_expr(condition)?.into_int_value();
                            self.builder
                                .build_conditional_branch(value, loop_body, loop_after)
                                .unwrap();
                        }
                        AsyncControlContext::For { update, .. } => {
                            self.builder.position_at_end(continue_target);
                            self.emit_stmt(update, poll)?;
                            if !self.current_block_terminated() {
                                self.builder
                                    .build_unconditional_branch(condition_block)
                                    .unwrap();
                            }
                        }
                        AsyncControlContext::ForOf { .. } => {
                            self.builder.position_at_end(continue_target);
                            let (_, _, index_slot) = async_for_of_slots
                                .get(&AsyncForOfSlotKey::Statement(await_site.outer_index))
                                .copied()
                                .ok_or_else(|| {
                                    "internal: async nested for...of frame slots are missing"
                                        .to_string()
                                })?;
                            let index = self
                                .builder
                                .build_load(
                                    self.context.i64_type(),
                                    index_slot,
                                    "async.control.for_of.update.index",
                                )
                                .unwrap()
                                .into_int_value();
                            let next = self
                                .builder
                                .build_int_add(
                                    index,
                                    self.context.i64_type().const_int(1, false),
                                    "async.control.for_of.next.index",
                                )
                                .unwrap();
                            self.builder.build_store(index_slot, next).unwrap();
                            self.builder
                                .build_unconditional_branch(condition_block)
                                .unwrap();
                        }
                        AsyncControlContext::Block { .. }
                        | AsyncControlContext::If { .. }
                        | AsyncControlContext::Try { .. } => {
                            unreachable!(
                                "legacy async control context cannot contain blocks or ifs"
                            )
                        }
                    }
                    self.pop_scope();
                    self.bind_async_frame_locals();
                    self.builder.position_at_end(loop_after);
                }
                // A suspending `if` inside a `try` converges here from both the
                // fulfilled branch and the recovered catch, so the finally
                // starts once for the whole try/catch/finally.
                if let Some(context) = try_context {
                    if !self.current_block_terminated() {
                        if let Some(finally_group) = finally_await_groups
                            .iter()
                            .find(|group| group.outer_index == await_site.outer_index)
                        {
                            let preceding = finally_await_groups
                                .iter()
                                .take_while(|candidate| {
                                    candidate.mode_storage != finally_group.mode_storage
                                })
                                .map(|candidate| candidate.sites.len())
                                .sum::<usize>();
                            let finally_state =
                                await_sites.len() + catch_resume_blocks.len() + preceding + 1;
                            self.emit_async_begin_finally(
                                poll,
                                frame_type,
                                frame,
                                state_pointer,
                                finally_state as u64,
                                finally_group,
                                None,
                            )?;
                            let recovered = blocks
                                .try_blocks
                                .get(&await_site.outer_index)
                                .copied()
                                .ok_or_else(|| {
                                    "internal: async finally has no recovered block".to_string()
                                })?;
                            self.builder.position_at_end(recovered);
                        } else if !context.finally_body.is_empty() {
                            for statement in &context.finally_body {
                                self.emit_stmt(statement, poll)?;
                            }
                        }
                    }
                }
            }
        }
        if let AsyncAwaitKind::IfBothBranches {
            contexts,
            exit_depth,
            if_id,
            after,
            in_then,
            final_in_branch,
            try_context,
            ..
        } = &await_site.kind
        {
            let loop_targets =
                self.recursive_control_loop_targets(await_site.outer_index, contexts, blocks);
            if let Some((continue_target, after_target, finally_depth)) = loop_targets {
                self.push_loop_control_with_finally_depth(
                    continue_target,
                    after_target,
                    finally_depth,
                );
            }
            self.push_scope();
            for statement in after {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_scope();
            if loop_targets.is_some() {
                self.pop_loop_control();
            }
            if !final_in_branch {
                if !self.current_block_terminated() {
                    let (next_state, next_site) = await_sites
                        .iter()
                        .enumerate()
                        .skip(segment_index)
                        .find(|(_, candidate)| {
                            matches!(
                                candidate.kind,
                                AsyncAwaitKind::IfBothBranches {
                                    if_id: candidate_id,
                                    in_then: candidate_then,
                                    ..
                                } if candidate_id == *if_id && candidate_then == *in_then
                            )
                        })
                        .map(|(index, site)| (index + 1, site))
                        .ok_or_else(|| {
                            "internal: async branch continuation state is missing".to_string()
                        })?;
                    self.emit_async_suspend_dependency(
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        next_state as u64,
                        &next_site.dependency,
                    )?;
                }
                return Ok(AsyncSegmentFlow::SkipRest);
            }
            // The selected path completed; converge at the shared join so code
            // following the `if` and enclosing completion handling run once.
            let join = blocks
                .if_branch_path_blocks
                .get(if_id)
                .copied()
                .ok_or_else(|| "internal: async if continuation was not initialized".to_string())?;
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(join).unwrap();
            }
            // Sites are collected as the complete `then` chain followed by the
            // complete `else` chain. The first completed path only contributes
            // its edge; the last path materializes the shared continuation once.
            if *in_then {
                return Ok(AsyncSegmentFlow::SkipRest);
            }
            self.builder.position_at_end(join);
            if *exit_depth < contexts.len() {
                self.finish_recursive_control_path_to(
                    await_site.outer_index,
                    contexts,
                    *exit_depth,
                    await_sites,
                    catch_await_groups,
                    finally_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                )?;
            }
            if let Some(context) = try_context {
                if !self.current_block_terminated() {
                    if let Some(finally_group) = finally_await_groups
                        .iter()
                        .find(|group| group.outer_index == await_site.outer_index)
                    {
                        let preceding = finally_await_groups
                            .iter()
                            .take_while(|candidate| {
                                candidate.mode_storage != finally_group.mode_storage
                            })
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let finally_state =
                            await_sites.len() + catch_resume_blocks.len() + preceding + 1;
                        self.emit_async_begin_finally(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            finally_state as u64,
                            finally_group,
                            None,
                        )?;
                        let recovered = blocks
                            .try_blocks
                            .get(&await_site.outer_index)
                            .copied()
                            .ok_or_else(|| {
                                "internal: async finally has no recovered block".to_string()
                            })?;
                        self.builder.position_at_end(recovered);
                    } else if !context.finally_body.is_empty() {
                        for statement in &context.finally_body {
                            self.emit_stmt(statement, poll)?;
                        }
                    }
                }
            }
        }
        if let AsyncAwaitKind::Switch {
            switch_id,
            await_clause,
            after,
            final_in_clause,
            final_in_switch,
            entry_guard,
            context,
            ..
        } = &await_site.kind
        {
            let switch = blocks
                .switch_blocks
                .get(switch_id)
                .cloned()
                .ok_or_else(|| {
                    "internal: async switch continuation was not initialized".to_string()
                })?;
            if *final_in_clause {
                self.bind_async_switch_guard_for_of(entry_guard.as_ref())?;
                let nested_loop =
                    entry_guard
                        .as_ref()
                        .filter(|guard| guard.repeat)
                        .and_then(|_| {
                            blocks
                                .switch_clause_loop_blocks
                                .get(&(*switch_id, *await_clause))
                                .copied()
                        });
                if let Some((condition, bypass)) = nested_loop {
                    self.push_loop_control(condition, bypass);
                }
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if nested_loop.is_some() {
                    self.pop_loop_control();
                }
                if !self.current_block_terminated() {
                    let fallthrough = nested_loop
                        .map(|(condition, _)| condition)
                        .or_else(|| switch.clause_fallthrough.get(*await_clause).copied())
                        .ok_or_else(|| {
                            "internal: async switch clause continuation is missing".to_string()
                        })?;
                    self.builder
                        .build_unconditional_branch(fallthrough)
                        .unwrap();
                }
            }
            self.pop_scope();
            self.pop_break_target();
            if switch_context_control {
                self.pop_loop_control();
            }
            if *final_in_switch {
                self.builder.position_at_end(switch.end);
                self.finish_async_switch_context(
                    await_site.outer_index,
                    *switch_id,
                    context.as_ref(),
                    await_sites,
                    catch_await_groups,
                    finally_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                )?;
            } else if *final_in_clause {
                return Ok(AsyncSegmentFlow::SkipRest);
            }
        }
        if let AsyncAwaitKind::WhileBody {
            after,
            final_in_body,
            ..
        } = &await_site.kind
        {
            if *final_in_body {
                let (condition, loop_after) = blocks
                    .while_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async while-body continuation was not initialized".to_string()
                    })?;
                self.push_loop_control(condition, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(condition).unwrap();
                }
                self.builder.position_at_end(loop_after);
            }
        }
        if let AsyncAwaitKind::DoWhileBody {
            cond,
            after,
            final_in_body,
            ..
        } = &await_site.kind
        {
            if *final_in_body {
                let (loop_body, condition, loop_after) = blocks
                    .do_while_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async do/while-body continuation was not initialized".to_string()
                    })?;
                self.push_loop_control(condition, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(condition).unwrap();
                }
                self.builder.position_at_end(condition);
                let condition_value = self.emit_condition_value(cond)?;
                self.builder
                    .build_conditional_branch(condition_value, loop_body, loop_after)
                    .unwrap();
                self.builder.position_at_end(loop_after);
            }
        }
        if let AsyncAwaitKind::ForBody {
            update,
            after,
            final_in_body,
            ..
        } = &await_site.kind
        {
            if *final_in_body {
                let (_, update_block, condition, loop_after) = blocks
                    .for_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for-body continuation was not initialized".to_string()
                    })?;
                self.push_loop_control(update_block, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder
                        .build_unconditional_branch(update_block)
                        .unwrap();
                }
                self.builder.position_at_end(update_block);
                self.emit_stmt(update, poll)?;
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(condition).unwrap();
                }
                self.builder.position_at_end(loop_after);
                self.pop_scope();
            }
        }
        if let AsyncAwaitKind::ForOfBody {
            after,
            final_in_body,
            ..
        } = &await_site.kind
        {
            if *final_in_body {
                let (condition, update, loop_after) = blocks
                    .for_of_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for...of continuation was not initialized".to_string()
                    })?;
                self.push_loop_control(update, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(update).unwrap();
                }
                self.builder.position_at_end(update);
                let (_, _, index_slot) = async_for_of_slots
                    .get(&AsyncForOfSlotKey::Statement(await_site.outer_index))
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for...of frame slots are missing".to_string()
                    })?;
                let index = self
                    .builder
                    .build_load(
                        self.context.i64_type(),
                        index_slot,
                        "async.for_of.update.index",
                    )
                    .unwrap()
                    .into_int_value();
                let next = self
                    .builder
                    .build_int_add(
                        index,
                        self.context.i64_type().const_int(1, false),
                        "async.for_of.next.index",
                    )
                    .unwrap();
                self.builder.build_store(index_slot, next).unwrap();
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(loop_after);
            }
        }
        Ok(AsyncSegmentFlow::Proceed)
    }

    #[allow(clippy::too_many_arguments)]
    /// Installs a jump target for the synchronous stretch of a suspending
    /// `try`, when its `catch` can run without suspending.
    ///
    /// Returns the pieces the catch block needs, or `None` when the catch
    /// itself awaits: a suspending catch has to resume on a later poll call and
    /// cannot be reached by a jump inside this one, so that combination stays
    /// refused by the checker instead of being miscompiled here.
    fn emit_async_synchronous_catch_entry(
        &mut self,
        await_site: &AsyncAwaitSite,
        catch_await_groups: &[AsyncCatchAwaitGroup],
        poll: FunctionValue<'ctx>,
    ) -> Result<Option<AsyncSynchronousCatch<'ctx>>, String> {
        let catch_suspends = catch_await_groups
            .iter()
            .any(|group| group.outer_index == await_site.outer_index);
        if catch_suspends {
            return Ok(None);
        }
        // A binding whose type has no layout here is one the asynchronous
        // machinery already refuses, with a message that says so. Installing a
        // target for it would replace that refusal with a panic while asking
        // for the layout.
        let AsyncAwaitKind::Try { catch_type, .. } = &await_site.kind else {
            return Ok(None);
        };
        if !self.catch_binding_has_a_layout(catch_type) {
            return Ok(None);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let context_type = self.catch_ctx_type();
        let error_slot = self
            .builder
            .build_alloca(context_type, "async.sync.try.error.storage")
            .unwrap();
        let context_slot = self
            .builder
            .build_alloca(context_type, "async.sync.try.context")
            .unwrap();
        // Every throw writes the ownership bit of the context it reaches, so
        // the field has to point at a real slot even on a path whose catch does
        // not read it back.
        let owned_slot = self
            .builder
            .build_alloca(self.context.bool_type(), "async.sync.try.error.owned")
            .unwrap();
        self.builder
            .build_store(owned_slot, self.context.bool_type().const_zero())
            .unwrap();
        let owned_field = self
            .builder
            .build_struct_gep(context_type, context_slot, 3, "async.sync.try.owned")
            .unwrap();
        self.builder.build_store(owned_field, owned_slot).unwrap();
        let catch_top = self.get_or_declare_catch_top().as_pointer_value();
        let previous = self
            .builder
            .build_load(pointer, catch_top, "async.sync.try.previous")
            .unwrap()
            .into_pointer_value();
        let previous_field = self
            .builder
            .build_struct_gep(context_type, context_slot, 2, "async.sync.try.previous")
            .unwrap();
        self.builder.build_store(previous_field, previous).unwrap();
        let error_field = self
            .builder
            .build_struct_gep(context_type, context_slot, 1, "async.sync.try.error")
            .unwrap();
        self.builder.build_store(error_field, error_slot).unwrap();
        self.builder.build_store(catch_top, context_slot).unwrap();
        let jump_buffer = self
            .builder
            .build_struct_gep(context_type, context_slot, 0, "async.sync.try.jump")
            .unwrap();
        let jumped = self
            .builder
            .build_call(
                self.declare_setjmp(),
                &[jump_buffer.into()],
                "async.sync.try.setjmp",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let caught = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::NE,
                jumped,
                self.context.i32_type().const_zero(),
                "async.sync.try.caught",
            )
            .unwrap();
        let body_block = self.context.append_basic_block(poll, "async.sync.try.body");
        let catch_block = self
            .context
            .append_basic_block(poll, "async.sync.try.catch");
        self.builder
            .build_conditional_branch(caught, catch_block, body_block)
            .unwrap();
        self.builder.position_at_end(body_block);
        // Anything that leaves the stretch early — a `return`, a `throw` this
        // `catch` does not handle — has to put the previous target back before
        // it goes, or a later throw would jump into a frame that is gone.
        let scope_depth = self.owned_native_vars.len().saturating_sub(1);
        self.catch_context_restores
            .push((catch_top, previous, scope_depth));
        Ok(Some(AsyncSynchronousCatch {
            catch_top,
            previous,
            error_slot,
            owned_slot,
            catch_block,
        }))
    }

    /// Whether a catch binding's type is one this module can lay out.
    ///
    /// An interface that is not registered here belongs to the refusal path in
    /// `emit_async_error_binding`, which names it; asking `llvm_type` for it
    /// panics instead.
    fn catch_binding_has_a_layout(&self, ty: &Type) -> bool {
        let resolved = self.resolve_type(ty);
        match transparent_codegen_type(&resolved) {
            Type::Named(name) => {
                self.interfaces.contains_key(name.as_str())
                    || self.declared_interfaces.contains_key(name.as_str())
                    || self.enums.contains_key(name.as_str())
            }
            _ => true,
        }
    }

    /// Emits the `catch` reached by a synchronous throw in a stretch that
    /// installed a jump target, and rejoins the try's continuation.
    ///
    /// The caller owns the success path: it restores the previous target and
    /// goes wherever that stretch was heading. This only fills in the block the
    /// jump lands on, and leaves the builder there, so the caller decides where
    /// emission continues.
    #[allow(clippy::too_many_arguments)]
    fn emit_async_synchronous_catch_handler(
        &mut self,
        entry: &AsyncSynchronousCatch<'ctx>,
        catch_binding: &str,
        catch_type: &Type,
        catch_body: &[Stmt],
        finally_body: &[Stmt],
        outer_index: usize,
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        self.builder.position_at_end(entry.catch_block);
        self.builder
            .build_store(entry.catch_top, entry.previous)
            .unwrap();
        // The value stays where the throw left it: that storage belongs to this
        // poll frame, which is the same frame the handler runs on. Binding it
        // directly is what the synchronous `catch` does, and it keeps one
        // owner, so the release below is the only one.
        self.push_scope();
        self.store_var(catch_binding, entry.error_slot, catch_type.clone());
        let tracks_owned_error = matches!(catch_type, Type::Str)
            || matches!(catch_type, Type::Named(name) if name == "Error");
        if tracks_owned_error {
            self.catch_error_owned_slots
                .push((catch_binding.to_string(), entry.owned_slot));
        }
        for statement in catch_body {
            if self.current_block_terminated() {
                break;
            }
            // A statement that leaves the handler releases first, unless it is
            // handing the caught value onward: `return error;` and
            // `throw error;` transfer it, everything else abandons it here.
            let transfers_binding = match statement.kind() {
                StmtKind::Return(Some(expression)) | StmtKind::Throw(expression) => {
                    matches!(expression.kind(), ExprKind::Ident(name) if name == catch_binding)
                }
                _ => false,
            };
            if tracks_owned_error
                && !transfers_binding
                && matches!(
                    statement.kind(),
                    StmtKind::Return(_)
                        | StmtKind::Throw(_)
                        | StmtKind::Break(_)
                        | StmtKind::Continue
                )
            {
                if matches!(catch_type, Type::Str) {
                    self.emit_conditional_catch_string_release(
                        poll,
                        entry.owned_slot,
                        entry.error_slot,
                    )?;
                } else {
                    self.emit_conditional_catch_error_release(
                        poll,
                        entry.owned_slot,
                        entry.error_slot,
                    )?;
                }
            }
            self.emit_stmt(statement, poll)?;
        }
        if !self.current_block_terminated() && tracks_owned_error {
            // Only when the handler falls out of its own end. A `return` or a
            // rethrow carries the value onward, and releasing it here would
            // free what the caller is about to read.
            if matches!(catch_type, Type::Str) {
                self.emit_conditional_catch_string_release(
                    poll,
                    entry.owned_slot,
                    entry.error_slot,
                )?;
            } else {
                self.emit_conditional_catch_error_release(
                    poll,
                    entry.owned_slot,
                    entry.error_slot,
                )?;
            }
        }
        if tracks_owned_error {
            self.catch_error_owned_slots.pop();
        }
        self.pop_scope();
        if !self.current_block_terminated() {
            for statement in finally_body {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
        }
        if !self.current_block_terminated() {
            let recovered = blocks
                .try_blocks
                .get(&outer_index)
                .copied()
                .ok_or_else(|| "internal: async try continuation is missing".to_string())?;
            self.builder.build_unconditional_branch(recovered).unwrap();
        }
        Ok(())
    }

    /// Restores the jump target the stretch replaced, on the path where nothing
    /// was thrown.
    fn end_async_synchronous_catch_stretch(&mut self, entry: &AsyncSynchronousCatch<'ctx>) {
        self.catch_context_restores.pop();
        if !self.current_block_terminated() {
            self.builder
                .build_store(entry.catch_top, entry.previous)
                .unwrap();
        }
    }

    fn emit_async_catch_only_try(
        &mut self,
        group: &AsyncCatchAwaitGroup,
        try_body: &[Stmt],
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let context_type = self.catch_ctx_type();
        let (error_frame_slot, error_type) = self
            .async_frame_slot(&group.storage_name)
            .ok_or_else(|| "internal: async catch error has no frame slot".to_string())?;
        let error_slot = self
            .builder
            .build_alloca(self.llvm_type(&error_type), "async.try.error")
            .unwrap();
        let context_slot = self
            .builder
            .build_alloca(context_type, "async.try.context")
            .unwrap();
        // Every throw that reaches a context writes its ownership bit
        // unconditionally, regardless of what the catch does with it, so this
        // field has to hold a valid slot even though this path's catch body
        // does not read it. Leaving it as whatever `build_alloca` produced was
        // a wild pointer: the write in `emit_throw_value_in_async` landed
        // wherever that garbage happened to point.
        let owned_slot = self
            .builder
            .build_alloca(self.context.bool_type(), "async.try.error.owned")
            .unwrap();
        self.builder
            .build_store(owned_slot, self.context.bool_type().const_zero())
            .unwrap();
        let owned_field = self
            .builder
            .build_struct_gep(context_type, context_slot, 3, "async.try.context.owned")
            .unwrap();
        self.builder.build_store(owned_field, owned_slot).unwrap();
        let catch_top = self.get_or_declare_catch_top().as_pointer_value();
        let previous = self
            .builder
            .build_load(pointer, catch_top, "async.try.previous")
            .unwrap()
            .into_pointer_value();
        let previous_field = self
            .builder
            .build_struct_gep(context_type, context_slot, 2, "async.try.context.previous")
            .unwrap();
        self.builder.build_store(previous_field, previous).unwrap();
        let error_field = self
            .builder
            .build_struct_gep(context_type, context_slot, 1, "async.try.context.error")
            .unwrap();
        self.builder.build_store(error_field, error_slot).unwrap();
        self.builder.build_store(catch_top, context_slot).unwrap();
        let jump_buffer = self
            .builder
            .build_struct_gep(context_type, context_slot, 0, "async.try.jump.buffer")
            .unwrap();
        let jumped = self
            .builder
            .build_call(
                self.declare_setjmp(),
                &[jump_buffer.into()],
                "async.try.setjmp",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let caught = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::NE,
                jumped,
                self.context.i32_type().const_zero(),
                "async.try.caught",
            )
            .unwrap();
        let try_block = self.context.append_basic_block(poll, "async.try.body");
        let catch_block = self
            .context
            .append_basic_block(poll, "async.try.catch.entry");
        let recovered = self.context.append_basic_block(poll, "async.try.recovered");
        blocks.try_blocks.insert(group.outer_index, recovered);
        self.builder
            .build_conditional_branch(caught, catch_block, try_block)
            .unwrap();

        self.builder.position_at_end(try_block);
        if !group.finally_body.is_empty() {
            self.finally_scopes.push(FinallyScope {
                body: group.finally_body.clone(),
                catches_throw: false,
                loop_depth: self.loop_stack.len(),
            });
        }
        self.push_scope();
        let catch_scope_depth = self.owned_native_vars.len().saturating_sub(1);
        self.catch_context_restores
            .push((catch_top, previous, catch_scope_depth));
        for statement in try_body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(statement, poll)?;
        }
        self.catch_context_restores.pop();
        self.pop_scope();
        if !group.finally_body.is_empty() {
            self.finally_scopes.pop();
        }
        if !self.current_block_terminated() {
            self.builder.build_store(catch_top, previous).unwrap();
            for statement in &group.finally_body {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(recovered).unwrap();
            }
        }

        self.builder.position_at_end(catch_block);
        self.builder.build_store(catch_top, previous).unwrap();
        let error = self
            .builder
            .build_load(
                self.llvm_type(&error_type),
                error_slot,
                "async.try.caught.error",
            )
            .unwrap();
        // A synchronously thrown `Error` may contain static string fields. The
        // catch frame outlives the setjmp stack storage and owns its cleanup, so
        // clone the value deeply instead of treating borrowed fields as owned.
        self.emit_async_clone_value_into(error_frame_slot, error, &error_type)?;
        self.mark_async_frame_slot_initialized(error_frame_slot, true);
        if !group.finally_body.is_empty() {
            self.finally_scopes.push(FinallyScope {
                body: group.finally_body.clone(),
                catches_throw: true,
                loop_depth: self.loop_stack.len(),
            });
        }
        self.push_scope();
        self.store_var(
            &group.catch_binding,
            error_frame_slot,
            group.catch_type.clone(),
        );
        for statement in &group.sites[0].before {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(statement, poll)?;
        }
        if !self.current_block_terminated() {
            let preceding = catch_await_groups
                .iter()
                .take_while(|candidate| candidate.storage_name != group.storage_name)
                .map(|candidate| candidate.sites.len())
                .sum::<usize>();
            let catch_state = await_sites.len() + preceding + 1;
            self.emit_async_suspend_dependency(
                poll,
                frame_type,
                frame,
                state_pointer,
                catch_state as u64,
                &group.sites[0].dependency,
            )?;
        }
        self.pop_scope();
        if !group.finally_body.is_empty() {
            self.finally_scopes.pop();
        }
        self.builder.position_at_end(recovered);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_switch_dispatch(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        expr: &Expr,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        await_sites: &[AsyncAwaitSite],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let subject_type = self
            .expr_type_hint(expr)
            .ok_or_else(|| "error: cannot infer type for async switch expression".to_string())?;
        let subject = self.emit_expr(expr)?;
        self.emit_async_switch_dispatch_value(
            outer_index,
            switch_id,
            &subject_type,
            subject,
            false,
            cases,
            default,
            default_index,
            await_sites,
            blocks,
            poll,
            frame_type,
            frame,
            state_pointer,
            async_for_of_slots,
        )
    }

    fn begin_async_switch_context(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        context: Option<&AsyncSwitchContext>,
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let Some(context) = context else {
            return Ok(());
        };
        if blocks.switch_context_blocks.contains_key(&switch_id) {
            return Ok(());
        }
        match context {
            AsyncSwitchContext::Recursive {
                contexts,
                enter_depth,
                ..
            } => {
                self.begin_recursive_control_path_from(
                    outer_index,
                    contexts,
                    *enter_depth,
                    await_sites,
                    catch_await_groups,
                    finally_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                )?;
                blocks
                    .switch_context_blocks
                    .insert(switch_id, AsyncSwitchContextBlocks::Recursive);
            }
            AsyncSwitchContext::If {
                cond,
                before,
                other,
                switch_in_then,
                ..
            } => {
                let selected = self
                    .context
                    .append_basic_block(poll, "async.switch.context.if.selected");
                let alternative = self
                    .context
                    .append_basic_block(poll, "async.switch.context.if.other");
                let join = self
                    .context
                    .append_basic_block(poll, "async.switch.context.if.join");
                let condition = self.emit_condition_value(cond)?;
                let (then_block, else_block) = if *switch_in_then {
                    (selected, alternative)
                } else {
                    (alternative, selected)
                };
                self.builder
                    .build_conditional_branch(condition, then_block, else_block)
                    .unwrap();
                self.builder.position_at_end(alternative);
                self.push_scope();
                for statement in other {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(join).unwrap();
                }
                self.builder.position_at_end(selected);
                self.push_scope();
                for statement in before {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_scope();
                blocks
                    .switch_context_blocks
                    .insert(switch_id, AsyncSwitchContextBlocks::If { join });
            }
            AsyncSwitchContext::While { cond, before, .. } => {
                self.push_scope();
                let condition = self
                    .context
                    .append_basic_block(poll, "async.switch.context.while.condition");
                let body = self
                    .context
                    .append_basic_block(poll, "async.switch.context.while.body");
                let after = self
                    .context
                    .append_basic_block(poll, "async.switch.context.while.after");
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(condition);
                let tested = self.emit_condition_value(cond)?;
                self.builder
                    .build_conditional_branch(tested, body, after)
                    .unwrap();
                self.builder.position_at_end(body);
                self.push_loop_control(condition, after);
                for statement in before {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                blocks.switch_context_blocks.insert(
                    switch_id,
                    AsyncSwitchContextBlocks::While { condition, after },
                );
            }
            AsyncSwitchContext::DoWhile { before, .. } => {
                self.push_scope();
                let body = self
                    .context
                    .append_basic_block(poll, "async.switch.context.do.body");
                let condition = self
                    .context
                    .append_basic_block(poll, "async.switch.context.do.condition");
                let after = self
                    .context
                    .append_basic_block(poll, "async.switch.context.do.after");
                self.builder.build_unconditional_branch(body).unwrap();
                self.builder.position_at_end(body);
                self.push_loop_control(condition, after);
                for statement in before {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                blocks.switch_context_blocks.insert(
                    switch_id,
                    AsyncSwitchContextBlocks::DoWhile {
                        condition,
                        body,
                        after,
                    },
                );
            }
            AsyncSwitchContext::For {
                init, cond, before, ..
            } => {
                self.push_scope();
                self.emit_stmt(init, poll)?;
                let condition = self
                    .context
                    .append_basic_block(poll, "async.switch.context.for.condition");
                let body = self
                    .context
                    .append_basic_block(poll, "async.switch.context.for.body");
                let update = self
                    .context
                    .append_basic_block(poll, "async.switch.context.for.update");
                let after = self
                    .context
                    .append_basic_block(poll, "async.switch.context.for.after");
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(condition);
                let tested = self.emit_condition_value(cond)?;
                self.builder
                    .build_conditional_branch(tested, body, after)
                    .unwrap();
                self.builder.position_at_end(body);
                self.push_loop_control(update, after);
                for statement in before {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                blocks.switch_context_blocks.insert(
                    switch_id,
                    AsyncSwitchContextBlocks::For {
                        condition,
                        update,
                        after,
                    },
                );
            }
            AsyncSwitchContext::ForOf {
                name,
                iterable,
                element_type,
                before,
                ..
            } => {
                self.push_scope();
                let (data_slot, length_slot, index_slot) = async_for_of_slots
                    .get(&AsyncForOfSlotKey::SwitchContext(outer_index))
                    .copied()
                    .ok_or_else(|| {
                        "internal: nested async for...of switch has no frame slots".to_string()
                    })?;
                let array = self.emit_expr(iterable)?.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "async.switch.for_of.data")
                    .unwrap();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "async.switch.for_of.length")
                    .unwrap();
                self.builder.build_store(data_slot, data).unwrap();
                self.builder.build_store(length_slot, length).unwrap();
                self.builder
                    .build_store(index_slot, self.context.i64_type().const_zero())
                    .unwrap();
                let condition = self
                    .context
                    .append_basic_block(poll, "async.switch.context.for_of.condition");
                let body = self
                    .context
                    .append_basic_block(poll, "async.switch.context.for_of.body");
                let update = self
                    .context
                    .append_basic_block(poll, "async.switch.context.for_of.update");
                let after = self
                    .context
                    .append_basic_block(poll, "async.switch.context.for_of.after");
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(condition);
                let index = self
                    .builder
                    .build_load(
                        self.context.i64_type(),
                        index_slot,
                        "async.switch.for_of.index",
                    )
                    .unwrap()
                    .into_int_value();
                let length = self
                    .builder
                    .build_load(
                        self.context.i64_type(),
                        length_slot,
                        "async.switch.for_of.length",
                    )
                    .unwrap()
                    .into_int_value();
                let has_next = self
                    .builder
                    .build_int_compare(
                        IntPredicate::ULT,
                        index,
                        length,
                        "async.switch.for_of.has_next",
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(has_next, body, after)
                    .unwrap();
                self.builder.position_at_end(body);
                let data = self
                    .builder
                    .build_load(
                        self.context.ptr_type(inkwell::AddressSpace::default()),
                        data_slot,
                        "async.switch.for_of.data.load",
                    )
                    .unwrap()
                    .into_pointer_value();
                let element_pointer = unsafe {
                    self.builder
                        .build_gep(
                            self.llvm_type(element_type),
                            data,
                            &[index],
                            "async.switch.for_of.element.pointer",
                        )
                        .unwrap()
                };
                let element = self
                    .builder
                    .build_load(
                        self.llvm_type(element_type),
                        element_pointer,
                        "async.switch.for_of.element",
                    )
                    .unwrap();
                let (binding_slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                    "internal: nested async for...of binding has no frame slot".to_string()
                })?;
                self.builder.build_store(binding_slot, element).unwrap();
                self.store_var(name, binding_slot, element_type.clone());
                self.push_loop_control(update, after);
                for statement in before {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                blocks.switch_context_blocks.insert(
                    switch_id,
                    AsyncSwitchContextBlocks::ForOf {
                        condition,
                        update,
                        after,
                        index: index_slot,
                    },
                );
            }
            AsyncSwitchContext::Try {
                before,
                finally_body,
                ..
            } => {
                let join = self
                    .context
                    .append_basic_block(poll, "async.switch.context.try.join");
                blocks.try_blocks.insert(outer_index, join);
                blocks
                    .switch_context_blocks
                    .insert(switch_id, AsyncSwitchContextBlocks::Try { join });
                if !finally_body.is_empty() {
                    self.finally_scopes.push(FinallyScope {
                        body: finally_body.clone(),
                        catches_throw: true,
                        loop_depth: self.loop_stack.len(),
                    });
                }
                for statement in before {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if !finally_body.is_empty() {
                    self.finally_scopes.pop();
                }
            }
        }
        Ok(())
    }

    fn finish_async_switch_context(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        context: Option<&AsyncSwitchContext>,
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let Some(context) = context else {
            return Ok(());
        };
        let context_blocks = blocks
            .switch_context_blocks
            .get(&switch_id)
            .copied()
            .ok_or_else(|| "internal: nested async switch context is missing".to_string())?;
        match (context, context_blocks) {
            (
                AsyncSwitchContext::Recursive {
                    contexts,
                    exit_depth,
                    ..
                },
                AsyncSwitchContextBlocks::Recursive,
            ) => {
                self.finish_recursive_control_path_to(
                    outer_index,
                    contexts,
                    *exit_depth,
                    await_sites,
                    catch_await_groups,
                    finally_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                )?;
            }
            (AsyncSwitchContext::If { after, .. }, AsyncSwitchContextBlocks::If { join }) => {
                self.push_scope();
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(join).unwrap();
                }
                self.builder.position_at_end(join);
            }
            (
                AsyncSwitchContext::While { after, .. },
                AsyncSwitchContextBlocks::While {
                    condition,
                    after: loop_after,
                    ..
                },
            ) => {
                self.push_loop_control(condition, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(condition).unwrap();
                }
                self.pop_scope();
                self.builder.position_at_end(loop_after);
            }
            (
                AsyncSwitchContext::DoWhile { cond, after, .. },
                AsyncSwitchContextBlocks::DoWhile {
                    condition,
                    body,
                    after: loop_after,
                },
            ) => {
                self.push_loop_control(condition, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(condition).unwrap();
                }
                self.builder.position_at_end(condition);
                let tested = self.emit_condition_value(cond)?;
                self.builder
                    .build_conditional_branch(tested, body, loop_after)
                    .unwrap();
                self.pop_scope();
                self.builder.position_at_end(loop_after);
            }
            (
                AsyncSwitchContext::For { update, after, .. },
                AsyncSwitchContextBlocks::For {
                    condition,
                    update: update_block,
                    after: loop_after,
                    ..
                },
            ) => {
                self.push_loop_control(update_block, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                if !self.current_block_terminated() {
                    self.builder
                        .build_unconditional_branch(update_block)
                        .unwrap();
                }
                self.builder.position_at_end(update_block);
                self.emit_stmt(update, poll)?;
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(condition).unwrap();
                }
                self.pop_scope();
                self.builder.position_at_end(loop_after);
            }
            (
                AsyncSwitchContext::ForOf { after, .. },
                AsyncSwitchContextBlocks::ForOf {
                    condition,
                    update,
                    after: loop_after,
                    index,
                },
            ) => {
                self.push_loop_control(update, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(update).unwrap();
                }
                self.builder.position_at_end(update);
                let current = self
                    .builder
                    .build_load(
                        self.context.i64_type(),
                        index,
                        "async.switch.for_of.current",
                    )
                    .unwrap()
                    .into_int_value();
                let next = self
                    .builder
                    .build_int_add(
                        current,
                        self.context.i64_type().const_int(1, false),
                        "async.switch.for_of.next",
                    )
                    .unwrap();
                self.builder.build_store(index, next).unwrap();
                self.builder.build_unconditional_branch(condition).unwrap();
                self.pop_scope();
                self.builder.position_at_end(loop_after);
            }
            (
                AsyncSwitchContext::Try {
                    after,
                    finally_body,
                    ..
                },
                AsyncSwitchContextBlocks::Try { join },
            ) => {
                let finally_group = finally_await_groups
                    .iter()
                    .find(|group| group.outer_index == outer_index);
                let async_completion = finally_group.and_then(|group| group.completion.as_ref());
                if !finally_body.is_empty() && async_completion.is_none() {
                    self.finally_scopes.push(FinallyScope {
                        body: finally_body.clone(),
                        catches_throw: true,
                        loop_depth: self.loop_stack.len(),
                    });
                }
                if let Some(completion) = async_completion {
                    let entry = self
                        .context
                        .append_basic_block(poll, "async.switch.finally.completion.entry");
                    let catch_group = catch_await_groups.iter().find(|group| {
                        group.outer_index == outer_index && group.recursive_try_depth.is_none()
                    });
                    let throw_entry = catch_group.map(|_| {
                        self.context
                            .append_basic_block(poll, "async.switch.catch.throw")
                    });
                    let (mode_slot, _) = self
                        .async_frame_slot(&completion.mode_storage)
                        .ok_or_else(|| {
                            "internal: async switch finally completion mode has no frame slot"
                                .to_string()
                        })?;
                    let (throw_slot, _) = self
                        .async_frame_slot(&completion.throw_storage)
                        .ok_or_else(|| {
                            "internal: async switch finally completion throw has no frame slot"
                                .to_string()
                        })?;
                    let return_slot = self
                        .async_frame_slot(&completion.return_storage)
                        .map(|(slot, ty)| (slot, self.resolve_type(&ty)));
                    let return_storage = return_slot
                        .is_some()
                        .then(|| completion.return_storage.clone());
                    blocks.finally_completion_blocks.insert(
                        finally_group.unwrap().mode_storage.clone(),
                        AsyncFinallyCompletionBlocks {
                            entry,
                            normal: join,
                            break_target: self.break_targets.last().map(|target| target.block),
                            continue_target: self.loop_stack.last().map(|(target, _, _)| *target),
                        },
                    );
                    self.async_finally_completion_scopes
                        .push(AsyncFinallyCompletionScope {
                            mode_slot,
                            return_slot,
                            return_storage,
                            entry,
                            throw_entry,
                            throw_storage: completion.throw_storage.clone(),
                            break_target: self.break_targets.last().cloned(),
                            continue_target: self
                                .loop_stack
                                .last()
                                .map(|(target, _, depth)| (*target, *depth)),
                            throw_slot,
                            intercept_throw: true,
                        });
                    for statement in after {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.async_finally_completion_scopes.pop();
                    if !self.current_block_terminated() {
                        self.builder
                            .build_store(mode_slot, self.context.i32_type().const_zero())
                            .unwrap();
                        self.builder.build_unconditional_branch(entry).unwrap();
                    }
                    self.builder.position_at_end(entry);
                    let preceding = finally_await_groups
                        .iter()
                        .take_while(|candidate| candidate.outer_index != outer_index)
                        .map(|candidate| candidate.sites.len())
                        .sum::<usize>();
                    let finally_state = await_sites.len()
                        + catch_await_groups
                            .iter()
                            .map(|group| group.sites.len())
                            .sum::<usize>()
                        + preceding
                        + 1;
                    self.emit_async_begin_finally(
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        finally_state as u64,
                        finally_group.ok_or_else(|| {
                            "internal: async switch finally completion has no await group"
                                .to_string()
                        })?,
                        None,
                    )?;
                    if let (Some(catch_group), Some(throw_entry)) = (catch_group, throw_entry) {
                        self.builder.position_at_end(throw_entry);
                        let message = self
                            .builder
                            .build_load(
                                self.string_abi_type(),
                                throw_slot,
                                "async.switch.throw.message",
                            )
                            .unwrap()
                            .into_struct_value();
                        let (error_slot, _) = self
                            .async_frame_slot(&catch_group.storage_name)
                            .ok_or_else(|| {
                                "internal: async switch catch error has no frame slot".to_string()
                            })?;
                        self.push_scope();
                        let resolved_catch_type = self.resolve_type(&catch_group.catch_type);
                        let catch_message: BasicValueEnum<'ctx> = match &resolved_catch_type {
                            Type::Str => message.into(),
                            Type::Named(name) if name == "Error" => self
                                .builder
                                .build_insert_value(
                                    self.llvm_type(&resolved_catch_type)
                                        .into_struct_type()
                                        .const_zero(),
                                    message,
                                    0,
                                    "async.switch.catch.error",
                                )
                                .map_err(|error| {
                                    format!(
                                        "error: failed to construct async switch `Error` binding: {error}"
                                    )
                                })?
                                .into_struct_value()
                                .into(),
                            _ => {
                                return Err(format!(
                                    "error: async switch catch binding `{}` cannot preserve a synchronous throw across suspension",
                                    catch_group.catch_binding
                                ));
                            }
                        };
                        self.builder.build_store(error_slot, catch_message).unwrap();
                        self.mark_async_frame_value_initialized(&catch_group.storage_name, true);
                        self.store_var(&catch_group.catch_binding, error_slot, resolved_catch_type);
                        self.builder
                            .build_store(throw_slot, self.null_string())
                            .unwrap();
                        self.mark_async_frame_value_initialized(&completion.throw_storage, false);
                        self.builder
                            .build_store(mode_slot, self.context.i32_type().const_zero())
                            .unwrap();
                        for statement in &catch_group.sites[0].before {
                            if self.current_block_terminated() {
                                break;
                            }
                            self.emit_stmt(statement, poll)?;
                        }
                        self.pop_scope();
                        if !self.current_block_terminated() {
                            let preceding_catch_sites = catch_await_groups
                                .iter()
                                .take_while(|candidate| {
                                    candidate.storage_name != catch_group.storage_name
                                })
                                .map(|candidate| candidate.sites.len())
                                .sum::<usize>();
                            self.emit_async_suspend_dependency(
                                poll,
                                frame_type,
                                frame,
                                state_pointer,
                                (await_sites.len() + preceding_catch_sites + 1) as u64,
                                &catch_group.sites[0].dependency,
                            )?;
                        }
                    }
                    self.builder.position_at_end(join);
                    return Ok(());
                }
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if !finally_body.is_empty() {
                    self.finally_scopes.pop();
                }
                if !self.current_block_terminated() {
                    if let Some(finally_group) = finally_group {
                        let preceding = finally_await_groups
                            .iter()
                            .take_while(|candidate| {
                                candidate.mode_storage != finally_group.mode_storage
                            })
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let finally_state = await_sites.len()
                            + catch_await_groups
                                .iter()
                                .map(|group| group.sites.len())
                                .sum::<usize>()
                            + preceding
                            + 1;
                        self.emit_async_begin_finally(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            finally_state as u64,
                            finally_group,
                            None,
                        )?;
                    } else {
                        for statement in finally_body {
                            self.emit_stmt(statement, poll)?;
                        }
                        if !self.current_block_terminated() {
                            self.builder.build_unconditional_branch(join).unwrap();
                        }
                    }
                }
                self.builder.position_at_end(join);
            }
            _ => {
                return Err("internal: nested async switch context block mismatch".to_string());
            }
        }
        Ok(())
    }

    fn push_async_switch_context_control(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        blocks: &AsyncBlockRegistry<'ctx>,
    ) -> bool {
        match blocks.switch_context_blocks.get(&switch_id).copied() {
            Some(AsyncSwitchContextBlocks::Recursive) => {
                let target = blocks
                    .recursive_control_blocks
                    .iter()
                    .filter_map(|(&(candidate_outer, depth), block)| {
                        if candidate_outer != outer_index {
                            return None;
                        }
                        let AsyncRecursiveControlBlocks::Loop {
                            continue_target,
                            after,
                            finally_depth,
                            ..
                        } = block
                        else {
                            return None;
                        };
                        Some((depth, *continue_target, *after, *finally_depth))
                    })
                    .max_by_key(|(depth, _, _, _)| *depth);
                if let Some((_, continue_target, after, finally_depth)) = target {
                    self.push_loop_control_with_finally_depth(
                        continue_target,
                        after,
                        finally_depth,
                    );
                    true
                } else {
                    false
                }
            }
            Some(AsyncSwitchContextBlocks::While {
                condition, after, ..
            })
            | Some(AsyncSwitchContextBlocks::DoWhile {
                condition, after, ..
            }) => {
                self.push_loop_control(condition, after);
                true
            }
            Some(AsyncSwitchContextBlocks::For { update, after, .. }) => {
                self.push_loop_control(update, after);
                true
            }
            Some(AsyncSwitchContextBlocks::ForOf { update, after, .. }) => {
                self.push_loop_control(update, after);
                true
            }
            _ => false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_switch_clause_guard_entry(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        clause_index: usize,
        site_index: usize,
        dependency: &Expr,
        guard: &AsyncSwitchClauseGuard,
        fallthrough: BasicBlock<'ctx>,
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let selected = self
            .context
            .append_basic_block(poll, "async.switch.nested.selected");
        let bypass = self
            .context
            .append_basic_block(poll, "async.switch.nested.bypass");
        let for_of = guard.for_of.as_ref();
        let for_of_slots = for_of
            .map(|_| {
                async_for_of_slots
                    .get(&AsyncForOfSlotKey::SwitchClause(outer_index, clause_index))
                    .copied()
                    .ok_or_else(|| {
                        "internal: nested switch for...of frame slots are missing".to_string()
                    })
            })
            .transpose()?;
        if let (Some(for_of), Some((data_slot, length_slot, index_slot))) = (for_of, for_of_slots) {
            let array = self.emit_expr(&for_of.iterable)?.into_struct_value();
            let data = self
                .builder
                .build_extract_value(array, 0, "async.switch.nested.for_of.data")
                .unwrap();
            let length = self
                .builder
                .build_extract_value(array, 1, "async.switch.nested.for_of.length")
                .unwrap();
            self.builder.build_store(data_slot, data).unwrap();
            self.builder.build_store(length_slot, length).unwrap();
            self.builder
                .build_store(index_slot, self.context.i64_type().const_zero())
                .unwrap();
        }
        let condition_block = guard.repeat.then(|| {
            self.context
                .append_basic_block(poll, "async.switch.nested.loop.condition")
        });
        if let Some(condition_block) = condition_block {
            let repeat_block = if guard.repeat_update.is_some() || for_of.is_some() {
                self.context
                    .append_basic_block(poll, "async.switch.nested.loop.update")
            } else {
                condition_block
            };
            blocks
                .switch_clause_loop_blocks
                .insert((switch_id, clause_index), (repeat_block, bypass));
            self.builder
                .build_unconditional_branch(if guard.enter_before_condition {
                    selected
                } else {
                    condition_block
                })
                .unwrap();
            if repeat_block != condition_block {
                self.builder.position_at_end(repeat_block);
                if let Some(update) = &guard.repeat_update {
                    self.emit_stmt(update, poll)?;
                } else if let Some((_, _, index_slot)) = for_of_slots {
                    let index = self
                        .builder
                        .build_load(
                            self.context.i64_type(),
                            index_slot,
                            "async.switch.nested.for_of.update.index",
                        )
                        .unwrap()
                        .into_int_value();
                    let next = self
                        .builder
                        .build_int_add(
                            index,
                            self.context.i64_type().const_int(1, false),
                            "async.switch.nested.for_of.next.index",
                        )
                        .unwrap();
                    self.builder.build_store(index_slot, next).unwrap();
                }
                if !self.current_block_terminated() {
                    self.builder
                        .build_unconditional_branch(condition_block)
                        .unwrap();
                }
            }
            self.builder.position_at_end(condition_block);
        }
        let condition = if let Some((_, length_slot, index_slot)) = for_of_slots {
            let index = self
                .builder
                .build_load(
                    self.context.i64_type(),
                    index_slot,
                    "async.switch.nested.for_of.index",
                )
                .unwrap()
                .into_int_value();
            let length = self
                .builder
                .build_load(
                    self.context.i64_type(),
                    length_slot,
                    "async.switch.nested.for_of.length",
                )
                .unwrap()
                .into_int_value();
            self.builder
                .build_int_compare(
                    IntPredicate::ULT,
                    index,
                    length,
                    "async.switch.nested.for_of.has_next",
                )
                .unwrap()
        } else {
            self.emit_condition_value(&guard.condition)?
        };
        let (then_block, else_block) = if guard.schedule_when_true {
            (selected, bypass)
        } else {
            (bypass, selected)
        };
        self.builder
            .build_conditional_branch(condition, then_block, else_block)
            .unwrap();
        self.builder.position_at_end(selected);
        if let (Some(for_of), Some((data_slot, _, index_slot))) = (for_of, for_of_slots) {
            let iterable_type = self
                .expr_type_hint(&for_of.iterable)
                .map(|ty| self.resolve_type(&ty))
                .ok_or_else(|| {
                    "internal: cannot infer nested switch for...of iterable type".to_string()
                })?;
            let Type::Array(element_type) = transparent_codegen_type(&iterable_type) else {
                return Err("internal: nested switch for...of iterable is not an array".to_string());
            };
            let element_type = self.resolve_type(element_type);
            if !element_type.is_copy() {
                return Err("internal: nested switch for...of element must be Copy".to_string());
            }
            let data = self
                .builder
                .build_load(
                    self.context.ptr_type(inkwell::AddressSpace::default()),
                    data_slot,
                    "async.switch.nested.for_of.data.load",
                )
                .unwrap()
                .into_pointer_value();
            let index = self
                .builder
                .build_load(
                    self.context.i64_type(),
                    index_slot,
                    "async.switch.nested.for_of.element.index",
                )
                .unwrap()
                .into_int_value();
            let element_pointer = unsafe {
                self.builder
                    .build_gep(
                        self.llvm_type(&element_type),
                        data,
                        &[index],
                        "async.switch.nested.for_of.element.pointer",
                    )
                    .unwrap()
            };
            let element = self
                .builder
                .build_load(
                    self.llvm_type(&element_type),
                    element_pointer,
                    "async.switch.nested.for_of.element",
                )
                .unwrap();
            let (binding_slot, _) = self.async_frame_slot(&for_of.name).ok_or_else(|| {
                "internal: nested switch for...of binding has no frame slot".to_string()
            })?;
            self.builder.build_store(binding_slot, element).unwrap();
            self.store_var(&for_of.name, binding_slot, element_type);
        }
        if condition_block.is_some() {
            let (repeat, _) = blocks.switch_clause_loop_blocks[&(switch_id, clause_index)];
            self.push_loop_control(repeat, bypass);
        }
        for statement in &guard.selected_before {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(statement, poll)?;
        }
        if condition_block.is_some() {
            self.pop_loop_control();
        }
        if !self.current_block_terminated() {
            self.emit_async_suspend_dependency(
                poll,
                frame_type,
                frame,
                state_pointer,
                (site_index + 1) as u64,
                dependency,
            )?;
        }
        self.builder.position_at_end(bypass);
        for statement in &guard.bypass {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(statement, poll)?;
        }
        if !self.current_block_terminated() {
            self.builder
                .build_unconditional_branch(fallthrough)
                .unwrap();
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_switch_dispatch_value(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        subject_type: &Type,
        subject: BasicValueEnum<'ctx>,
        owned_subject: bool,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        await_sites: &[AsyncAwaitSite],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let end = self.context.append_basic_block(poll, "async.switch.end");
        let case_blocks = (0..cases.len())
            .map(|index| {
                self.context
                    .append_basic_block(poll, &format!("async.switch.case.{index}"))
            })
            .collect::<Vec<_>>();
        let default_block = default.as_ref().map(|_| {
            self.context
                .append_basic_block(poll, "async.switch.default")
        });
        let unmatched = default_block.unwrap_or(end);
        let match_cleanup_blocks = owned_subject
            .then(|| {
                (0..cases.len())
                    .map(|index| {
                        self.context.append_basic_block(
                            poll,
                            &format!("async.switch.subject.drop.case.{index}"),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let unmatched_cleanup = owned_subject.then(|| {
            self.context
                .append_basic_block(poll, "async.switch.subject.drop.unmatched")
        });

        for (index, case) in cases.iter().enumerate() {
            let next_comparison = if index + 1 < cases.len() {
                self.context
                    .append_basic_block(poll, &format!("async.switch.next.{index}"))
            } else {
                unmatched_cleanup.unwrap_or(unmatched)
            };
            let equals = self.emit_async_switch_case_equality(
                subject_type,
                subject,
                &case.value,
                &format!("async.switch.cmp.{index}"),
            )?;
            let selected = match_cleanup_blocks
                .get(index)
                .copied()
                .unwrap_or(case_blocks[index]);
            self.builder
                .build_conditional_branch(equals, selected, next_comparison)
                .unwrap();
            if index + 1 < cases.len() {
                self.builder.position_at_end(next_comparison);
            }
        }
        if cases.is_empty() {
            self.builder
                .build_unconditional_branch(unmatched_cleanup.unwrap_or(unmatched))
                .unwrap();
        }
        if owned_subject {
            for (cleanup, selected) in match_cleanup_blocks.iter().zip(&case_blocks) {
                self.builder.position_at_end(*cleanup);
                self.emit_owned_native_value_free(subject, subject_type);
                self.builder.build_unconditional_branch(*selected).unwrap();
            }
            let cleanup = unmatched_cleanup
                .ok_or_else(|| "internal: owned switch subject has no cleanup block".to_string())?;
            self.builder.position_at_end(cleanup);
            self.emit_owned_native_value_free(subject, subject_type);
            self.builder.build_unconditional_branch(unmatched).unwrap();
        }

        let mut clauses = cases
            .iter()
            .enumerate()
            .map(|(index, case)| (case_blocks[index], case.body.as_slice()))
            .collect::<Vec<_>>();
        if let (Some(default_body), Some(default_block), Some(default_index)) =
            (default.as_ref(), default_block, default_index)
        {
            clauses.insert(default_index, (default_block, default_body));
        }
        let clause_fallthrough = (0..clauses.len())
            .map(|clause_index| {
                clauses
                    .get(clause_index + 1)
                    .map(|(block, _)| *block)
                    .unwrap_or(end)
            })
            .collect::<Vec<_>>();
        blocks.switch_blocks.insert(
            switch_id,
            AsyncSwitchBlocks {
                end,
                case_blocks: case_blocks.clone(),
                unmatched,
                clause_fallthrough: clause_fallthrough.clone(),
            },
        );

        let first_sites = await_sites
            .iter()
            .enumerate()
            .filter_map(|(site_index, site)| match &site.kind {
                AsyncAwaitKind::Switch {
                    switch_id: candidate,
                    await_clause,
                    before,
                    entry_guard,
                    first_in_clause: true,
                    ..
                } if site.outer_index == outer_index && *candidate == switch_id => Some((
                    *await_clause,
                    (site_index, site, before.as_slice(), entry_guard.as_ref()),
                )),
                _ => None,
            })
            .collect::<HashMap<_, _>>();
        let context_control =
            self.push_async_switch_context_control(outer_index, switch_id, blocks);
        self.push_break_target(end);
        for (clause_index, (block, body)) in clauses.iter().enumerate() {
            self.builder.position_at_end(*block);
            self.push_scope();
            let (statements, suspension) = if let Some((site_index, site, before, entry_guard)) =
                first_sites.get(&clause_index)
            {
                (*before, Some((*site_index, *site, *entry_guard)))
            } else {
                (*body, None)
            };
            for statement in statements {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if !self.current_block_terminated() {
                if let Some((site_index, site, entry_guard)) = suspension {
                    if let Some(entry_guard) = entry_guard {
                        self.emit_async_switch_clause_guard_entry(
                            outer_index,
                            switch_id,
                            clause_index,
                            site_index,
                            &site.dependency,
                            entry_guard,
                            clause_fallthrough[clause_index],
                            blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_for_of_slots,
                        )?;
                    } else {
                        self.emit_async_suspend_dependency(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            (site_index + 1) as u64,
                            &site.dependency,
                        )?;
                    }
                }
            }
            self.pop_scope();
            if !self.current_block_terminated() {
                self.builder
                    .build_unconditional_branch(clause_fallthrough[clause_index])
                    .unwrap();
            }
        }
        self.pop_break_target();
        if context_control {
            self.pop_loop_control();
        }
        if first_sites.is_empty() {
            self.builder.position_at_end(end);
        }
        Ok(())
    }

    fn store_async_switch_subject(
        &mut self,
        poll: FunctionValue<'ctx>,
        storage: &str,
        subject_type: &Type,
        subject: BasicValueEnum<'ctx>,
        transfer_ownership: bool,
        release_source: bool,
    ) -> Result<(), String> {
        let (slot, stored_type) = self.async_frame_slot(storage).ok_or_else(|| {
            "internal: suspending switch subject has no async frame slot".to_string()
        })?;
        let stored_type = self.resolve_type(&stored_type);
        if stored_type != self.resolve_type(subject_type) {
            return Err("internal: suspending switch subject frame type mismatch".to_string());
        }
        if stored_type.is_copy() || transfer_ownership {
            self.builder.build_store(slot, subject).unwrap();
        } else {
            self.emit_async_clone_value_into(slot, subject, &stored_type)?;
            if release_source {
                self.emit_owned_native_value_free(subject, &stored_type);
            }
        }
        self.store_var(storage, slot, stored_type);
        let _ = poll;
        Ok(())
    }

    fn finish_async_switch_subject(
        &mut self,
        poll: FunctionValue<'ctx>,
        storage: &str,
        subject_type: &Type,
    ) -> Result<(), String> {
        if subject_type.is_copy() {
            return Ok(());
        }
        let (slot, _) = self.async_frame_slot(storage).ok_or_else(|| {
            "internal: suspending switch subject has no async frame slot".to_string()
        })?;
        self.emit_async_drop_value_in_place(poll, slot, subject_type)?;
        self.mark_async_frame_slot_uninitialized(slot);
        let empty = self.emit_zero(subject_type)?;
        self.builder.build_store(slot, empty).unwrap();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn initialize_async_switch_case_blocks(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        await_sites: &[AsyncAwaitSite],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        if blocks.switch_blocks.contains_key(&switch_id) {
            return Ok(());
        }
        let dispatch = self
            .builder
            .get_insert_block()
            .ok_or_else(|| "internal: async switch dispatch has no insertion block".to_string())?;
        let end = self.context.append_basic_block(poll, "async.switch.end");
        let case_blocks = (0..cases.len())
            .map(|index| {
                self.context
                    .append_basic_block(poll, &format!("async.switch.case.{index}"))
            })
            .collect::<Vec<_>>();
        let default_block = default.as_ref().map(|_| {
            self.context
                .append_basic_block(poll, "async.switch.default")
        });
        let unmatched = default_block.unwrap_or(end);
        let mut clauses = cases
            .iter()
            .enumerate()
            .map(|(index, case)| (case_blocks[index], case.body.as_slice()))
            .collect::<Vec<_>>();
        if let (Some(default_body), Some(default_block), Some(default_index)) =
            (default.as_ref(), default_block, default_index)
        {
            clauses.insert(default_index, (default_block, default_body));
        }
        let clause_fallthrough = (0..clauses.len())
            .map(|clause_index| {
                clauses
                    .get(clause_index + 1)
                    .map(|(block, _)| *block)
                    .unwrap_or(end)
            })
            .collect::<Vec<_>>();
        blocks.switch_blocks.insert(
            switch_id,
            AsyncSwitchBlocks {
                end,
                case_blocks,
                unmatched,
                clause_fallthrough: clause_fallthrough.clone(),
            },
        );
        let first_sites = await_sites
            .iter()
            .enumerate()
            .filter_map(|(site_index, site)| match &site.kind {
                AsyncAwaitKind::Switch {
                    await_clause,
                    before,
                    entry_guard,
                    first_in_clause: true,
                    ..
                } if site.outer_index == outer_index => Some((
                    *await_clause,
                    (site_index, site, before.as_slice(), entry_guard.as_ref()),
                )),
                _ => None,
            })
            .collect::<HashMap<_, _>>();
        let context_control =
            self.push_async_switch_context_control(outer_index, switch_id, blocks);
        self.push_break_target(end);
        for (clause_index, (block, body)) in clauses.iter().enumerate() {
            self.builder.position_at_end(*block);
            self.push_scope();
            let (statements, suspension) = if let Some((site_index, site, before, entry_guard)) =
                first_sites.get(&clause_index)
            {
                (*before, Some((*site_index, *site, *entry_guard)))
            } else {
                (*body, None)
            };
            for statement in statements {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if !self.current_block_terminated() {
                if let Some((site_index, site, entry_guard)) = suspension {
                    if let Some(entry_guard) = entry_guard {
                        self.emit_async_switch_clause_guard_entry(
                            outer_index,
                            switch_id,
                            clause_index,
                            site_index,
                            &site.dependency,
                            entry_guard,
                            clause_fallthrough[clause_index],
                            blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_for_of_slots,
                        )?;
                    } else {
                        self.emit_async_suspend_dependency(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            (site_index + 1) as u64,
                            &site.dependency,
                        )?;
                    }
                }
            }
            self.pop_scope();
            if !self.current_block_terminated() {
                self.builder
                    .build_unconditional_branch(clause_fallthrough[clause_index])
                    .unwrap();
            }
        }
        self.pop_break_target();
        if context_control {
            self.pop_loop_control();
        }
        self.builder.position_at_end(dispatch);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_switch_case_dispatch(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        subject_type: &Type,
        subject_storage: &str,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        start_case: usize,
        await_sites: &[AsyncAwaitSite],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_expression_slots: &HashMap<Span, PointerValue<'ctx>>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        self.initialize_async_switch_case_blocks(
            outer_index,
            switch_id,
            cases,
            default,
            default_index,
            await_sites,
            blocks,
            poll,
            frame_type,
            frame,
            state_pointer,
            async_for_of_slots,
        )?;
        let (subject_slot, _) = self.async_frame_slot(subject_storage).ok_or_else(|| {
            "internal: suspending switch subject has no async frame slot".to_string()
        })?;
        let subject = self
            .builder
            .build_load(
                self.llvm_type(subject_type),
                subject_slot,
                "async.switch.subject.load",
            )
            .unwrap();
        let switch = blocks
            .switch_blocks
            .get(&switch_id)
            .cloned()
            .ok_or_else(|| "internal: async switch blocks were not initialized".to_string())?;
        for (case_index, case) in cases.iter().enumerate().skip(start_case) {
            if let Some((site_index, site)) = await_sites.iter().enumerate().find(|(_, site)| {
                site.outer_index == outer_index
                    && matches!(
                        site.kind,
                        AsyncAwaitKind::SwitchCaseExpression {
                            case_index: candidate,
                            switch_id: candidate_switch,
                            ..
                        } if candidate_switch == switch_id && candidate == case_index
                    )
            }) {
                if let AsyncAwaitKind::SwitchCaseExpression {
                    span,
                    payload_type,
                    prefixes,
                    guard,
                    ..
                } = &site.kind
                {
                    self.store_async_expression_prefixes(prefixes, async_expression_slots)?;
                    if let Some(guard) = guard {
                        let schedule = self
                            .context
                            .append_basic_block(poll, "async.switch.case.guard.schedule");
                        let bypass = self
                            .context
                            .append_basic_block(poll, "async.switch.case.guard.bypass");
                        let condition = match &guard.kind {
                            AsyncExpressionGuardKind::Boolean { .. } => {
                                self.emit_condition_value(&guard.condition)?
                            }
                            AsyncExpressionGuardKind::Optional { .. } => {
                                let value = self.emit_expr(&guard.condition)?.into_pointer_value();
                                self.builder
                                    .build_is_null(value, "async.switch.case.guard.is_null")
                                    .unwrap()
                            }
                        };
                        let schedule_when_true = match &guard.kind {
                            AsyncExpressionGuardKind::Boolean { schedule_when_true } => {
                                *schedule_when_true
                            }
                            AsyncExpressionGuardKind::Optional { schedule_when_null } => {
                                *schedule_when_null
                            }
                        };
                        let (then_block, else_block) = if schedule_when_true {
                            (schedule, bypass)
                        } else {
                            (bypass, schedule)
                        };
                        self.builder
                            .build_conditional_branch(condition, then_block, else_block)
                            .unwrap();
                        self.builder.position_at_end(schedule);
                        self.emit_async_suspend_dependency(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            (site_index + 1) as u64,
                            &site.dependency,
                        )?;
                        self.builder.position_at_end(bypass);
                        let await_slot = *async_expression_slots.get(span).ok_or_else(|| {
                            "internal: guarded async switch case has no payload slot".to_string()
                        })?;
                        self.async_await_values
                            .last_mut()
                            .unwrap()
                            .insert(*span, (await_slot, payload_type.clone()));
                        let next = self.context.append_basic_block(
                            poll,
                            &format!("async.switch.guarded.next.{case_index}"),
                        );
                        let selected = self.context.append_basic_block(
                            poll,
                            &format!("async.switch.guarded.selected.{case_index}"),
                        );
                        let equals = self.emit_async_switch_case_equality(
                            subject_type,
                            subject,
                            &case.value,
                            &format!("async.switch.guarded.cmp.{case_index}"),
                        )?;
                        self.async_await_values.last_mut().unwrap().remove(span);
                        self.drop_async_switch_case_expression_temporaries(
                            poll,
                            case_index,
                            await_sites,
                            async_expression_slots,
                        )?;
                        self.builder
                            .build_conditional_branch(equals, selected, next)
                            .unwrap();
                        self.builder.position_at_end(selected);
                        self.finish_async_switch_subject(poll, subject_storage, subject_type)?;
                        self.builder
                            .build_unconditional_branch(switch.case_blocks[case_index])
                            .unwrap();
                        self.builder.position_at_end(next);
                        return self.emit_async_switch_case_dispatch(
                            outer_index,
                            switch_id,
                            subject_type,
                            subject_storage,
                            cases,
                            default,
                            default_index,
                            case_index + 1,
                            await_sites,
                            blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_expression_slots,
                            async_for_of_slots,
                        );
                    }
                }
                return self.emit_async_suspend_dependency(
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    (site_index + 1) as u64,
                    &site.dependency,
                );
            }
            let next = self
                .context
                .append_basic_block(poll, &format!("async.switch.next.{case_index}"));
            let selected = self.context.append_basic_block(
                poll,
                &format!("async.switch.subject.drop.case.{case_index}"),
            );
            let equals = self.emit_async_switch_case_equality(
                subject_type,
                subject,
                &case.value,
                &format!("async.switch.cmp.{case_index}"),
            )?;
            self.builder
                .build_conditional_branch(equals, selected, next)
                .unwrap();
            self.builder.position_at_end(selected);
            self.finish_async_switch_subject(poll, subject_storage, subject_type)?;
            self.builder
                .build_unconditional_branch(switch.case_blocks[case_index])
                .unwrap();
            self.builder.position_at_end(next);
        }
        self.finish_async_switch_subject(poll, subject_storage, subject_type)?;
        self.builder
            .build_unconditional_branch(switch.unmatched)
            .unwrap();
        Ok(())
    }

    fn emit_async_switch_case_equality(
        &mut self,
        subject_type: &Type,
        subject: BasicValueEnum<'ctx>,
        case_value: &Expr,
        name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        if *subject_type == Type::Str {
            let value = self.emit_expr(case_value)?;
            let equals = self
                .emit_string_equality(subject.into_struct_value(), value.into_struct_value(), true)?
                .into_int_value();
            self.emit_async_cleanup_source_expression(value, subject_type, case_value)?;
            Ok(equals)
        } else {
            let case_value = if is_integer_type(subject_type) {
                self.emit_expr_as(case_value, subject_type)?
            } else {
                self.emit_expr(case_value)?
            };
            Ok(self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    subject.into_int_value(),
                    case_value.into_int_value(),
                    name,
                )
                .unwrap())
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_switch_case_resume(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        subject_type: &Type,
        subject_storage: &str,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        case_index: usize,
        span: Span,
        payload_type: &Type,
        _prefixes: &[(Expr, Type)],
        _guard: Option<&AsyncExpressionGuard>,
        final_in_case_expression: bool,
        case_value: BasicValueEnum<'ctx>,
        await_sites: &[AsyncAwaitSite],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_expression_slots: &HashMap<Span, PointerValue<'ctx>>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        self.initialize_async_switch_case_blocks(
            outer_index,
            switch_id,
            cases,
            default,
            default_index,
            await_sites,
            blocks,
            poll,
            frame_type,
            frame,
            state_pointer,
            async_for_of_slots,
        )?;
        let case_slot = *async_expression_slots
            .get(&span)
            .ok_or_else(|| "internal: async switch case payload has no frame slot".to_string())?;
        self.builder.build_store(case_slot, case_value).unwrap();
        self.async_await_values
            .last_mut()
            .unwrap()
            .insert(span, (case_slot, payload_type.clone()));
        if !final_in_case_expression {
            let current_site_index = await_sites
                .iter()
                .position(|site| {
                    site.outer_index == outer_index
                        && matches!(
                            site.kind,
                            AsyncAwaitKind::SwitchCaseExpression {
                                case_index: candidate,
                                span: candidate_span,
                                switch_id: candidate_switch,
                                ..
                            } if candidate_switch == switch_id && candidate == case_index && candidate_span == span
                        )
                })
                .ok_or_else(|| {
                    "internal: resumed async switch case has no await state".to_string()
                })?;
            let (site_index, next_site) = await_sites
                .iter()
                .enumerate()
                .skip(current_site_index + 1)
                .find(|(_, site)| {
                    site.outer_index == outer_index
                        && matches!(
                            site.kind,
                            AsyncAwaitKind::SwitchCaseExpression {
                                case_index: candidate,
                                switch_id: candidate_switch,
                                ..
                            } if candidate_switch == switch_id && candidate == case_index
                        )
                })
                .ok_or_else(|| {
                    "internal: async switch case continuation has no next await state".to_string()
                })?;
            if let AsyncAwaitKind::SwitchCaseExpression { prefixes, .. } = &next_site.kind {
                self.store_async_expression_prefixes(prefixes, async_expression_slots)?;
            }
            return self.emit_async_suspend_dependency(
                poll,
                frame_type,
                frame,
                state_pointer,
                (site_index + 1) as u64,
                &next_site.dependency,
            );
        }
        let (subject_slot, _) = self.async_frame_slot(subject_storage).ok_or_else(|| {
            "internal: suspending switch subject has no async frame slot".to_string()
        })?;
        let subject = self
            .builder
            .build_load(
                self.llvm_type(subject_type),
                subject_slot,
                "async.switch.subject.resume",
            )
            .unwrap();
        let equals = self.emit_async_switch_case_equality(
            subject_type,
            subject,
            &cases[case_index].value,
            &format!("async.switch.awaited.cmp.{case_index}"),
        )?;
        self.drop_async_switch_case_expression_temporaries(
            poll,
            case_index,
            await_sites,
            async_expression_slots,
        )?;
        let selected = self
            .context
            .append_basic_block(poll, "async.switch.awaited.selected");
        let next = self
            .context
            .append_basic_block(poll, "async.switch.awaited.next");
        self.builder
            .build_conditional_branch(equals, selected, next)
            .unwrap();
        self.builder.position_at_end(selected);
        self.finish_async_switch_subject(poll, subject_storage, subject_type)?;
        let selected_case = blocks
            .switch_blocks
            .get(&switch_id)
            .and_then(|switch| switch.case_blocks.get(case_index))
            .copied()
            .ok_or_else(|| "internal: awaited switch case block is missing".to_string())?;
        self.builder
            .build_unconditional_branch(selected_case)
            .unwrap();
        self.builder.position_at_end(next);
        self.emit_async_switch_case_dispatch(
            outer_index,
            switch_id,
            subject_type,
            subject_storage,
            cases,
            default,
            default_index,
            case_index + 1,
            await_sites,
            blocks,
            poll,
            frame_type,
            frame,
            state_pointer,
            async_expression_slots,
            async_for_of_slots,
        )
    }

    fn store_async_expression_prefixes(
        &mut self,
        prefixes: &[(Expr, Type)],
        async_expression_slots: &HashMap<Span, PointerValue<'ctx>>,
    ) -> Result<(), String> {
        for (prefix, prefix_type) in prefixes {
            if self
                .async_await_values
                .last()
                .is_some_and(|values| values.contains_key(&prefix.span))
            {
                continue;
            }
            let value = self.emit_expr_as(prefix, prefix_type)?;
            let slot = *async_expression_slots
                .get(&prefix.span)
                .ok_or_else(|| "internal: async evaluation prefix has no frame slot".to_string())?;
            self.builder.build_store(slot, value).unwrap();
            self.async_await_values
                .last_mut()
                .unwrap()
                .insert(prefix.span, (slot, prefix_type.clone()));
        }
        Ok(())
    }

    fn drop_async_switch_case_expression_temporaries(
        &mut self,
        poll: FunctionValue<'ctx>,
        case_index: usize,
        await_sites: &[AsyncAwaitSite],
        async_expression_slots: &HashMap<Span, PointerValue<'ctx>>,
    ) -> Result<(), String> {
        let mut temporaries = Vec::new();
        for site in await_sites {
            let AsyncAwaitKind::SwitchCaseExpression {
                case_index: candidate,
                span,
                payload_type,
                prefixes,
                ..
            } = &site.kind
            else {
                continue;
            };
            if *candidate != case_index {
                continue;
            }
            temporaries.extend(
                prefixes
                    .iter()
                    .map(|(prefix, ty)| (prefix.span, ty.clone())),
            );
            temporaries.push((*span, payload_type.clone()));
        }
        temporaries.sort_by_key(|(span, _)| span.start);
        temporaries.dedup_by_key(|(span, _)| *span);
        for (span, ty) in temporaries.into_iter().rev() {
            if self
                .async_await_values
                .last()
                .is_none_or(|values| !values.contains_key(&span))
            {
                continue;
            }
            let slot = *async_expression_slots
                .get(&span)
                .ok_or_else(|| "internal: async switch temporary has no frame slot".to_string())?;
            if !ty.is_copy() && !self.current_block_terminated() {
                self.emit_async_drop_value_in_place(poll, slot, &ty)?;
                self.mark_async_frame_slot_uninitialized(slot);
                self.builder
                    .build_store(slot, self.llvm_type(&ty).const_zero())
                    .unwrap();
            }
            self.async_await_values.last_mut().unwrap().remove(&span);
        }
        Ok(())
    }

    fn bind_async_switch_previous_locals(&mut self, previous: &[Stmt]) {
        for statement in previous {
            let StmtKind::VarDecl { name, .. } = statement.kind() else {
                continue;
            };
            if let Some((slot, ty)) = self.async_frame_slot(name) {
                self.store_var(name, slot, ty);
            }
        }
    }

    fn bind_async_switch_guard_for_of(
        &mut self,
        guard: Option<&AsyncSwitchClauseGuard>,
    ) -> Result<(), String> {
        let Some(for_of) = guard.and_then(|guard| guard.for_of.as_ref()) else {
            return Ok(());
        };
        let iterable_type = self
            .expr_type_hint(&for_of.iterable)
            .map(|ty| self.resolve_type(&ty))
            .ok_or_else(|| {
                "internal: cannot infer resumed nested switch for...of iterable type".to_string()
            })?;
        let Type::Array(element_type) = transparent_codegen_type(&iterable_type) else {
            return Err(
                "internal: resumed nested switch for...of iterable is not an array".to_string(),
            );
        };
        let element_type = self.resolve_type(element_type);
        let (binding_slot, _) = self.async_frame_slot(&for_of.name).ok_or_else(|| {
            "internal: resumed nested switch for...of binding has no frame slot".to_string()
        })?;
        self.store_var(&for_of.name, binding_slot, element_type);
        Ok(())
    }

    fn recursive_control_loop_targets(
        &self,
        outer_index: usize,
        contexts: &[AsyncControlContext],
        blocks: &AsyncBlockRegistry<'ctx>,
    ) -> Option<(BasicBlock<'ctx>, BasicBlock<'ctx>, usize)> {
        contexts
            .iter()
            .enumerate()
            .rev()
            .find_map(|(depth, context)| {
                matches!(
                    context,
                    AsyncControlContext::While { .. }
                        | AsyncControlContext::DoWhile { .. }
                        | AsyncControlContext::For { .. }
                        | AsyncControlContext::ForOf { .. }
                )
                .then(|| blocks.recursive_control_blocks.get(&(outer_index, depth)))
                .flatten()
                .and_then(|blocks| match blocks {
                    AsyncRecursiveControlBlocks::Loop {
                        continue_target,
                        after,
                        finally_depth,
                        ..
                    } => Some((*continue_target, *after, *finally_depth)),
                    _ => None,
                })
            })
    }

    fn emit_recursive_control_statements(
        &mut self,
        statements: &[Stmt],
        outer_index: usize,
        active_contexts: &[AsyncControlContext],
        blocks: &AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let loop_targets =
            self.recursive_control_loop_targets(outer_index, active_contexts, blocks);
        if let Some((continue_target, after, finally_depth)) = loop_targets {
            self.push_loop_control_with_finally_depth(continue_target, after, finally_depth);
        }
        for statement in statements {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(statement, poll)?;
        }
        if loop_targets.is_some() {
            self.pop_loop_control();
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn begin_recursive_control_path_from(
        &mut self,
        outer_index: usize,
        contexts: &[AsyncControlContext],
        enter_depth: usize,
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        for (depth, context) in contexts.iter().enumerate().skip(enter_depth) {
            match context {
                AsyncControlContext::Block { before, .. } => {
                    blocks
                        .recursive_control_blocks
                        .insert((outer_index, depth), AsyncRecursiveControlBlocks::Block);
                    self.emit_recursive_control_statements(
                        before,
                        outer_index,
                        &contexts[..depth],
                        blocks,
                        poll,
                    )?;
                }
                AsyncControlContext::If {
                    condition,
                    before,
                    other,
                    selected_in_then,
                    ..
                } => {
                    let selected = self
                        .context
                        .append_basic_block(poll, "async.recursive.if.selected");
                    let alternative = self
                        .context
                        .append_basic_block(poll, "async.recursive.if.alternative");
                    let join = self
                        .context
                        .append_basic_block(poll, "async.recursive.if.after");
                    blocks.recursive_control_blocks.insert(
                        (outer_index, depth),
                        AsyncRecursiveControlBlocks::If { join },
                    );
                    let value = self.emit_expr(condition)?.into_int_value();
                    let (then_block, else_block) = if *selected_in_then {
                        (selected, alternative)
                    } else {
                        (alternative, selected)
                    };
                    self.builder
                        .build_conditional_branch(value, then_block, else_block)
                        .unwrap();
                    self.builder.position_at_end(alternative);
                    self.push_scope();
                    self.emit_recursive_control_statements(
                        other,
                        outer_index,
                        &contexts[..depth],
                        blocks,
                        poll,
                    )?;
                    self.pop_scope();
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(join).unwrap();
                    }
                    self.builder.position_at_end(selected);
                    self.push_scope();
                    self.emit_recursive_control_statements(
                        before,
                        outer_index,
                        &contexts[..=depth],
                        blocks,
                        poll,
                    )?;
                }
                AsyncControlContext::Try {
                    try_id,
                    finally_body,
                    before,
                    ..
                } => {
                    let suspending_finally =
                        direct_awaits_in_block(finally_body).is_some_and(|sites| !sites.is_empty());
                    let join = self
                        .context
                        .append_basic_block(poll, "async.recursive.try.after");
                    blocks.recursive_control_blocks.insert(
                        (outer_index, depth),
                        AsyncRecursiveControlBlocks::Try { join },
                    );
                    blocks.recursive_try_blocks.insert(*try_id, join);
                    let async_finally = finally_await_groups
                        .iter()
                        .find(|group| group.recursive_try_id == Some(*try_id));
                    if let Some(group) = async_finally {
                        let loop_targets = self.recursive_control_loop_targets(
                            outer_index,
                            &contexts[..depth],
                            blocks,
                        );
                        let completion = group.completion.as_ref().ok_or_else(|| {
                            "internal: recursive async finally has no completion storage"
                                .to_string()
                        })?;
                        let entry = self
                            .context
                            .append_basic_block(poll, "async.recursive.finally.entry");
                        let (mode_slot, _) = self
                            .async_frame_slot(&completion.mode_storage)
                            .ok_or_else(|| {
                                "internal: recursive async finally mode has no frame slot"
                                    .to_string()
                            })?;
                        let (throw_slot, _) = self
                            .async_frame_slot(&completion.throw_storage)
                            .ok_or_else(|| {
                                "internal: recursive async finally throw has no frame slot"
                                    .to_string()
                            })?;
                        let return_slot = self
                            .async_frame_slot(&completion.return_storage)
                            .map(|(slot, ty)| (slot, self.resolve_type(&ty)));
                        let return_storage = return_slot
                            .is_some()
                            .then(|| completion.return_storage.clone());
                        blocks.finally_completion_blocks.insert(
                            group.mode_storage.clone(),
                            AsyncFinallyCompletionBlocks {
                                entry,
                                normal: join,
                                break_target: loop_targets.map(|(_, target, _)| target),
                                continue_target: loop_targets.map(|(target, _, _)| target),
                            },
                        );
                        self.async_finally_completion_scopes
                            .push(AsyncFinallyCompletionScope {
                                mode_slot,
                                return_slot,
                                return_storage,
                                entry,
                                throw_entry: None,
                                throw_storage: completion.throw_storage.clone(),
                                break_target: loop_targets.map(|(_, target, finally_depth)| {
                                    BreakTarget {
                                        block: target,
                                        finally_depth,
                                        validation_depth: self.validation_cleanup_scopes.len(),
                                        scope_depth: self.owned_native_vars.len(),
                                        value_slot: None,
                                    }
                                }),
                                continue_target: loop_targets
                                    .map(|(target, _, finally_depth)| (target, finally_depth)),
                                throw_slot,
                                intercept_throw: false,
                            });
                        let preceding = finally_await_groups
                            .iter()
                            .take_while(|candidate| candidate.mode_storage != group.mode_storage)
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let state = await_sites.len()
                            + catch_await_groups
                                .iter()
                                .map(|candidate| candidate.sites.len())
                                .sum::<usize>()
                            + preceding
                            + 1;
                        let current = self.builder.get_insert_block().ok_or_else(|| {
                            "internal: recursive async finally entry has no source block"
                                .to_string()
                        })?;
                        self.builder.position_at_end(entry);
                        self.emit_async_begin_finally(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            state as u64,
                            group,
                            None,
                        )?;
                        self.builder.position_at_end(current);
                    }
                    if !finally_body.is_empty() && !suspending_finally {
                        let recursive_loop_depth = contexts[..depth]
                            .iter()
                            .filter(|context| {
                                matches!(
                                    context,
                                    AsyncControlContext::While { .. }
                                        | AsyncControlContext::DoWhile { .. }
                                        | AsyncControlContext::For { .. }
                                        | AsyncControlContext::ForOf { .. }
                                )
                            })
                            .count();
                        self.finally_scopes.push(FinallyScope {
                            body: finally_body.clone(),
                            catches_throw: true,
                            loop_depth: self.loop_stack.len() + recursive_loop_depth,
                        });
                    }
                    self.push_scope();
                    self.emit_recursive_control_statements(
                        before,
                        outer_index,
                        &contexts[..depth],
                        blocks,
                        poll,
                    )?;
                }
                AsyncControlContext::While {
                    condition, before, ..
                } => {
                    let loop_condition = self
                        .context
                        .append_basic_block(poll, "async.recursive.while.condition");
                    let loop_body = self
                        .context
                        .append_basic_block(poll, "async.recursive.while.body");
                    let loop_after = self
                        .context
                        .append_basic_block(poll, "async.recursive.while.after");
                    blocks.recursive_control_blocks.insert(
                        (outer_index, depth),
                        AsyncRecursiveControlBlocks::Loop {
                            body: loop_body,
                            continue_target: loop_condition,
                            condition: loop_condition,
                            after: loop_after,
                            finally_depth: self.finally_scopes.len(),
                        },
                    );
                    self.builder
                        .build_unconditional_branch(loop_condition)
                        .unwrap();
                    self.builder.position_at_end(loop_condition);
                    let value = self.emit_expr(condition)?.into_int_value();
                    self.builder
                        .build_conditional_branch(value, loop_body, loop_after)
                        .unwrap();
                    self.builder.position_at_end(loop_body);
                    self.push_scope();
                    self.emit_recursive_control_statements(
                        before,
                        outer_index,
                        &contexts[..=depth],
                        blocks,
                        poll,
                    )?;
                }
                AsyncControlContext::DoWhile { before, .. } => {
                    let loop_body = self
                        .context
                        .append_basic_block(poll, "async.recursive.do_while.body");
                    let loop_condition = self
                        .context
                        .append_basic_block(poll, "async.recursive.do_while.condition");
                    let loop_after = self
                        .context
                        .append_basic_block(poll, "async.recursive.do_while.after");
                    blocks.recursive_control_blocks.insert(
                        (outer_index, depth),
                        AsyncRecursiveControlBlocks::Loop {
                            body: loop_body,
                            continue_target: loop_condition,
                            condition: loop_condition,
                            after: loop_after,
                            finally_depth: self.finally_scopes.len(),
                        },
                    );
                    self.builder.build_unconditional_branch(loop_body).unwrap();
                    self.builder.position_at_end(loop_body);
                    self.push_scope();
                    self.emit_recursive_control_statements(
                        before,
                        outer_index,
                        &contexts[..=depth],
                        blocks,
                        poll,
                    )?;
                }
                AsyncControlContext::For {
                    init,
                    condition,
                    before,
                    ..
                } => {
                    let loop_body = self
                        .context
                        .append_basic_block(poll, "async.recursive.for.body");
                    let update = self
                        .context
                        .append_basic_block(poll, "async.recursive.for.update");
                    let loop_condition = self
                        .context
                        .append_basic_block(poll, "async.recursive.for.condition");
                    let loop_after = self
                        .context
                        .append_basic_block(poll, "async.recursive.for.after");
                    blocks.recursive_control_blocks.insert(
                        (outer_index, depth),
                        AsyncRecursiveControlBlocks::Loop {
                            body: loop_body,
                            continue_target: update,
                            condition: loop_condition,
                            after: loop_after,
                            finally_depth: self.finally_scopes.len(),
                        },
                    );
                    self.push_scope();
                    self.emit_stmt(init, poll)?;
                    self.bind_async_frame_locals();
                    if !self.current_block_terminated() {
                        self.builder
                            .build_unconditional_branch(loop_condition)
                            .unwrap();
                    }
                    self.builder.position_at_end(loop_condition);
                    let value = self.emit_expr(condition)?.into_int_value();
                    self.builder
                        .build_conditional_branch(value, loop_body, loop_after)
                        .unwrap();
                    self.builder.position_at_end(loop_body);
                    self.push_scope();
                    self.emit_recursive_control_statements(
                        before,
                        outer_index,
                        &contexts[..=depth],
                        blocks,
                        poll,
                    )?;
                }
                AsyncControlContext::ForOf {
                    name,
                    iterable,
                    element_type,
                    before,
                    ..
                } => {
                    let (data_slot, length_slot, index_slot) = async_for_of_slots
                        .get(&AsyncForOfSlotKey::RecursiveControl(outer_index, depth))
                        .copied()
                        .ok_or_else(|| {
                            "internal: recursive async for...of frame slots are missing".to_string()
                        })?;
                    let array = self.emit_expr(iterable)?.into_struct_value();
                    let data = self
                        .builder
                        .build_extract_value(array, 0, "async.recursive.for_of.data")
                        .unwrap();
                    let length = self
                        .builder
                        .build_extract_value(array, 1, "async.recursive.for_of.length")
                        .unwrap();
                    self.builder.build_store(data_slot, data).unwrap();
                    self.builder.build_store(length_slot, length).unwrap();
                    self.builder
                        .build_store(index_slot, self.context.i64_type().const_zero())
                        .unwrap();
                    let loop_body = self
                        .context
                        .append_basic_block(poll, "async.recursive.for_of.body");
                    let update = self
                        .context
                        .append_basic_block(poll, "async.recursive.for_of.update");
                    let loop_condition = self
                        .context
                        .append_basic_block(poll, "async.recursive.for_of.condition");
                    let loop_after = self
                        .context
                        .append_basic_block(poll, "async.recursive.for_of.after");
                    blocks.recursive_control_blocks.insert(
                        (outer_index, depth),
                        AsyncRecursiveControlBlocks::Loop {
                            body: loop_body,
                            continue_target: update,
                            condition: loop_condition,
                            after: loop_after,
                            finally_depth: self.finally_scopes.len(),
                        },
                    );
                    self.builder
                        .build_unconditional_branch(loop_condition)
                        .unwrap();
                    self.builder.position_at_end(loop_condition);
                    let index = self
                        .builder
                        .build_load(
                            self.context.i64_type(),
                            index_slot,
                            "async.recursive.for_of.index",
                        )
                        .unwrap()
                        .into_int_value();
                    let length = self
                        .builder
                        .build_load(
                            self.context.i64_type(),
                            length_slot,
                            "async.recursive.for_of.length",
                        )
                        .unwrap()
                        .into_int_value();
                    let has_next = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::ULT,
                            index,
                            length,
                            "async.recursive.for_of.has_next",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(has_next, loop_body, loop_after)
                        .unwrap();
                    self.builder.position_at_end(loop_body);
                    let data = self
                        .builder
                        .build_load(pointer, data_slot, "async.recursive.for_of.data.load")
                        .unwrap()
                        .into_pointer_value();
                    let element_pointer = unsafe {
                        self.builder
                            .build_gep(
                                self.llvm_type(element_type),
                                data,
                                &[index],
                                "async.recursive.for_of.element.pointer",
                            )
                            .unwrap()
                    };
                    let element = self
                        .builder
                        .build_load(
                            self.llvm_type(element_type),
                            element_pointer,
                            "async.recursive.for_of.element",
                        )
                        .unwrap();
                    let (binding_slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                        format!(
                            "internal: recursive async for...of binding `{name}` has no frame slot"
                        )
                    })?;
                    self.builder.build_store(binding_slot, element).unwrap();
                    self.push_scope();
                    self.store_var(name, binding_slot, element_type.clone());
                    self.emit_recursive_control_statements(
                        before,
                        outer_index,
                        &contexts[..=depth],
                        blocks,
                        poll,
                    )?;
                }
            }
            if self.current_block_terminated() {
                return Ok(());
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_recursive_control_path_to(
        &mut self,
        outer_index: usize,
        contexts: &[AsyncControlContext],
        exit_depth: usize,
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        blocks: &AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        for (depth, context) in contexts.iter().enumerate().rev() {
            if depth < exit_depth {
                continue;
            }
            match context {
                AsyncControlContext::Block { after, .. } => {
                    self.emit_recursive_control_statements(
                        after,
                        outer_index,
                        &contexts[..depth],
                        blocks,
                        poll,
                    )?;
                }
                AsyncControlContext::If { after, .. } => {
                    self.emit_recursive_control_statements(
                        after,
                        outer_index,
                        &contexts[..depth],
                        blocks,
                        poll,
                    )?;
                    self.pop_scope();
                    let AsyncRecursiveControlBlocks::If { join } = blocks
                        .recursive_control_blocks
                        .get(&(outer_index, depth))
                        .copied()
                        .ok_or_else(|| {
                            "internal: recursive async if continuation is missing".to_string()
                        })?
                    else {
                        return Err(
                            "internal: recursive async if block kind is invalid".to_string()
                        );
                    };
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(join).unwrap();
                    }
                    self.builder.position_at_end(join);
                }
                AsyncControlContext::Try {
                    try_id,
                    finally_body,
                    after,
                    ..
                } => {
                    let async_finally = finally_await_groups
                        .iter()
                        .find(|group| group.recursive_try_id == Some(*try_id));
                    self.emit_recursive_control_statements(
                        after,
                        outer_index,
                        &contexts[..depth],
                        blocks,
                        poll,
                    )?;
                    self.pop_scope();
                    if !finally_body.is_empty() && async_finally.is_none() {
                        self.finally_scopes.pop();
                    }
                    if let Some(group) = async_finally {
                        self.async_finally_completion_scopes.pop();
                        let completion = group.completion.as_ref().ok_or_else(|| {
                            "internal: recursive async finally has no completion storage"
                                .to_string()
                        })?;
                        let (mode_slot, _) = self
                            .async_frame_slot(&completion.mode_storage)
                            .ok_or_else(|| {
                                "internal: recursive async finally mode has no frame slot"
                                    .to_string()
                            })?;
                        if !self.current_block_terminated() {
                            self.builder
                                .build_store(mode_slot, self.context.i32_type().const_zero())
                                .unwrap();
                        }
                    }
                    if !self.current_block_terminated() && async_finally.is_none() {
                        for statement in finally_body {
                            self.emit_stmt(statement, poll)?;
                            if self.current_block_terminated() {
                                break;
                            }
                        }
                    }
                    let AsyncRecursiveControlBlocks::Try { join } = blocks
                        .recursive_control_blocks
                        .get(&(outer_index, depth))
                        .copied()
                        .ok_or_else(|| {
                            "internal: recursive async try continuation is missing".to_string()
                        })?
                    else {
                        return Err(
                            "internal: recursive async try block kind is invalid".to_string()
                        );
                    };
                    if !self.current_block_terminated() {
                        if let Some(group) = async_finally {
                            let preceding = finally_await_groups
                                .iter()
                                .take_while(|candidate| {
                                    candidate.mode_storage != group.mode_storage
                                })
                                .map(|candidate| candidate.sites.len())
                                .sum::<usize>();
                            let state = await_sites.len()
                                + catch_await_groups
                                    .iter()
                                    .map(|candidate| candidate.sites.len())
                                    .sum::<usize>()
                                + preceding
                                + 1;
                            self.emit_async_begin_finally(
                                poll,
                                frame_type,
                                frame,
                                state_pointer,
                                state as u64,
                                group,
                                None,
                            )?;
                        } else {
                            self.builder.build_unconditional_branch(join).unwrap();
                        }
                    }
                    self.builder.position_at_end(join);
                }
                AsyncControlContext::While { after, .. }
                | AsyncControlContext::DoWhile { after, .. }
                | AsyncControlContext::For { after, .. }
                | AsyncControlContext::ForOf { after, .. } => {
                    let AsyncRecursiveControlBlocks::Loop {
                        body,
                        continue_target,
                        condition,
                        after: loop_after,
                        ..
                    } = blocks
                        .recursive_control_blocks
                        .get(&(outer_index, depth))
                        .copied()
                        .ok_or_else(|| {
                            "internal: recursive async loop continuation is missing".to_string()
                        })?
                    else {
                        return Err(
                            "internal: recursive async loop block kind is invalid".to_string()
                        );
                    };
                    self.emit_recursive_control_statements(
                        after,
                        outer_index,
                        &contexts[..=depth],
                        blocks,
                        poll,
                    )?;
                    // Only the *body* scope is popped here. A `For` context's
                    // *init* scope (where the loop variable itself lives,
                    // e.g. `r` in `for (let r = 0; ...; r++)`) must stay open
                    // through `update` below, which reads and writes it --
                    // popping it first (as this used to do, unconditionally,
                    // right alongside the body scope) made the loop variable
                    // unresolvable ("`r` not in codegen scope") the moment a
                    // nested loop put an `await` inside an outer `for`. The
                    // non-async `emit_for` never has this problem because its
                    // init scope is popped once, after the whole loop -- this
                    // mirrors that ordering instead of popping both scopes up
                    // front.
                    self.pop_scope();
                    if !self.current_block_terminated() {
                        self.builder
                            .build_unconditional_branch(continue_target)
                            .unwrap();
                    }
                    match context {
                        AsyncControlContext::While { .. } => {}
                        AsyncControlContext::DoWhile {
                            condition: expression,
                            ..
                        } => {
                            self.builder.position_at_end(continue_target);
                            let value = self.emit_expr(expression)?.into_int_value();
                            self.builder
                                .build_conditional_branch(value, body, loop_after)
                                .unwrap();
                        }
                        AsyncControlContext::For { update, .. } => {
                            self.builder.position_at_end(continue_target);
                            self.emit_stmt(update, poll)?;
                            if !self.current_block_terminated() {
                                self.builder.build_unconditional_branch(condition).unwrap();
                            }
                        }
                        AsyncControlContext::ForOf { .. } => {
                            self.builder.position_at_end(continue_target);
                            let (_, _, index_slot) = async_for_of_slots
                                .get(&AsyncForOfSlotKey::RecursiveControl(outer_index, depth))
                                .copied()
                                .ok_or_else(|| {
                                    "internal: recursive async for...of frame slots are missing"
                                        .to_string()
                                })?;
                            let index = self
                                .builder
                                .build_load(
                                    self.context.i64_type(),
                                    index_slot,
                                    "async.recursive.for_of.update.index",
                                )
                                .unwrap()
                                .into_int_value();
                            let next = self
                                .builder
                                .build_int_add(
                                    index,
                                    self.context.i64_type().const_int(1, false),
                                    "async.recursive.for_of.next.index",
                                )
                                .unwrap();
                            self.builder.build_store(index_slot, next).unwrap();
                            self.builder.build_unconditional_branch(condition).unwrap();
                        }
                        AsyncControlContext::Block { .. }
                        | AsyncControlContext::If { .. }
                        | AsyncControlContext::Try { .. } => {
                            unreachable!()
                        }
                    }
                    // Now that `update` (if any) is done reading the loop
                    // variable, the `For` context's init scope can finally go
                    // -- the builder is already positioned past a terminator
                    // in the common case, so `pop_scope`'s own
                    // `current_block_terminated` guard skips emitting any
                    // cleanup into a block that already has one.
                    if matches!(context, AsyncControlContext::For { .. }) {
                        self.pop_scope();
                    }
                    self.builder.position_at_end(loop_after);
                    self.bind_async_frame_locals();
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_segment_body(
        &mut self,
        segment_index: usize,
        body: &[Stmt],
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_expression_slots: &HashMap<Span, PointerValue<'ctx>>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let end = await_sites
            .get(segment_index)
            .map(|site| site.outer_index)
            .unwrap_or(body.len());
        let start = if segment_index == 0 {
            0
        } else {
            let previous = await_sites[segment_index - 1].outer_index;
            if previous == end {
                end
            } else {
                previous + 1
            }
        };
        for (offset, stmt) in body[start..end].iter().enumerate() {
            let outer_index = start + offset;
            let catch_only = catch_await_groups
                .iter()
                .find(|group| {
                    group.outer_index == outer_index && group.recursive_try_depth.is_none()
                })
                .filter(|_| {
                    !await_sites.iter().any(|site| {
                        site.outer_index == outer_index
                            && matches!(site.kind, AsyncAwaitKind::Try { .. })
                    })
                });
            if let Some(group) = catch_only {
                let StmtKind::TryCatch { try_body, .. } = stmt.kind() else {
                    return Err(
                        "internal: async catch group is not attached to a try statement"
                            .to_string(),
                    );
                };
                self.emit_async_catch_only_try(
                    group,
                    try_body,
                    await_sites,
                    catch_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                )?;
            } else {
                self.emit_stmt(stmt, poll)?;
            }
            if self.current_block_terminated() {
                break;
            }
        }
        if self.current_block_terminated() || segment_index == await_sites.len() {
            return Ok(());
        }

        let await_site = &await_sites[segment_index];
        let initial_switch_context = match &await_site.kind {
            AsyncAwaitKind::SwitchSubject {
                switch_id, context, ..
            } => Some((*switch_id, context.as_ref())),
            AsyncAwaitKind::SwitchCaseExpression {
                first_in_switch: true,
                switch_id,
                context,
                ..
            }
            | AsyncAwaitKind::Switch {
                first_in_switch: true,
                switch_id,
                context,
                ..
            } => Some((*switch_id, context.as_ref())),
            _ => None,
        };
        if let Some((switch_id, context)) = initial_switch_context {
            self.begin_async_switch_context(
                await_site.outer_index,
                switch_id,
                context,
                await_sites,
                catch_await_groups,
                finally_await_groups,
                blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_for_of_slots,
            )?;
        }
        if let AsyncAwaitKind::ControlFlow {
            contexts,
            before,
            enter_depth,
            ..
        } = &await_site.kind
        {
            if *enter_depth < contexts.len() {
                self.begin_recursive_control_path_from(
                    await_site.outer_index,
                    contexts,
                    *enter_depth,
                    await_sites,
                    catch_await_groups,
                    finally_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                )?;
            }
            self.emit_recursive_control_statements(
                before,
                await_site.outer_index,
                contexts,
                blocks,
                poll,
            )?;
            if self.current_block_terminated() {
                return Ok(());
            }
        }
        if let AsyncAwaitKind::FinallyCompletion {
            contexts,
            enter_depth,
            try_body,
            catch_binding,
            catch_type,
            catch_body,
            before,
            mode_storage,
            throw_storage,
            return_storage,
            first_in_finally,
            ..
        } = &await_site.kind
        {
            if *first_in_finally {
                if *enter_depth < contexts.len() {
                    self.begin_recursive_control_path_from(
                        await_site.outer_index,
                        contexts,
                        *enter_depth,
                        await_sites,
                        catch_await_groups,
                        finally_await_groups,
                        blocks,
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        async_for_of_slots,
                    )?;
                }
                let entry = self
                    .context
                    .append_basic_block(poll, "async.finally.completion.entry");
                let normal = self
                    .context
                    .append_basic_block(poll, "async.finally.completion.normal");
                let break_target = self.break_targets.last().map(|target| target.block);
                let continue_target = self.loop_stack.last().map(|(target, _, _)| *target);
                blocks.finally_completion_blocks.insert(
                    mode_storage.clone(),
                    AsyncFinallyCompletionBlocks {
                        entry,
                        normal,
                        break_target,
                        continue_target,
                    },
                );
                let (mode_slot, _) = self.async_frame_slot(mode_storage).ok_or_else(|| {
                    "internal: async finally completion mode has no frame slot".to_string()
                })?;
                let return_slot = return_storage
                    .as_ref()
                    .map(|storage| {
                        self.async_frame_slot(storage)
                            .map(|(slot, ty)| (slot, self.resolve_type(&ty)))
                            .ok_or_else(|| {
                                "internal: async finally return value has no frame slot".to_string()
                            })
                    })
                    .transpose()?;
                let (throw_slot, _) = self.async_frame_slot(throw_storage).ok_or_else(|| {
                    "internal: async finally throw value has no frame slot".to_string()
                })?;
                let loop_targets =
                    self.recursive_control_loop_targets(await_site.outer_index, contexts, blocks);
                if let Some((continue_target, break_target, finally_depth)) = loop_targets {
                    self.push_loop_control_with_finally_depth(
                        continue_target,
                        break_target,
                        finally_depth,
                    );
                }
                self.async_finally_completion_scopes
                    .push(AsyncFinallyCompletionScope {
                        mode_slot,
                        return_slot,
                        return_storage: return_storage.clone(),
                        entry,
                        throw_entry: None,
                        throw_storage: throw_storage.clone(),
                        break_target: self.break_targets.last().cloned(),
                        continue_target: self
                            .loop_stack
                            .last()
                            .map(|(target, _, depth)| (*target, *depth)),
                        throw_slot,
                        intercept_throw: false,
                    });
                self.emit_try_catch(try_body, catch_binding, catch_type, catch_body, None, poll)?;
                self.async_finally_completion_scopes.pop();
                if loop_targets.is_some() {
                    self.pop_loop_control();
                }
                if !self.current_block_terminated() {
                    self.builder
                        .build_store(mode_slot, self.context.i32_type().const_zero())
                        .unwrap();
                    self.builder.build_unconditional_branch(entry).unwrap();
                }
                self.builder.position_at_end(entry);
            }
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if self.current_block_terminated() {
                return Ok(());
            }
        }
        if let AsyncAwaitKind::SwitchCaseExpression {
            switch_id,
            expr,
            cases,
            default,
            default_index,
            subject_type,
            subject_storage,
            first_in_switch,
            context: _,
            ..
        } = &await_site.kind
        {
            if !first_in_switch {
                return Err(
                    "internal: async switch case continuation was reached before dispatch"
                        .to_string(),
                );
            }
            let subject = self.emit_expr(expr)?;
            self.store_async_switch_subject(
                poll,
                subject_storage,
                subject_type,
                subject,
                false,
                self.async_owned_local_expression(subject_type, expr),
            )?;
            return self.emit_async_switch_case_dispatch(
                await_site.outer_index,
                *switch_id,
                subject_type,
                subject_storage,
                cases,
                default,
                *default_index,
                0,
                await_sites,
                blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_expression_slots,
                async_for_of_slots,
            );
        }
        if let AsyncAwaitKind::Switch {
            switch_id,
            expr,
            cases,
            default,
            default_index,
            previous,
            before,
            await_clause,
            entry_guard,
            first_in_clause,
            first_in_switch,
            ..
        } = &await_site.kind
        {
            if *first_in_switch {
                return self.emit_async_switch_dispatch(
                    await_site.outer_index,
                    *switch_id,
                    expr,
                    cases,
                    default,
                    *default_index,
                    await_sites,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                );
            }
            if *first_in_clause {
                return Err(
                    "internal: async switch clause entry was emitted more than once".to_string(),
                );
            }
            let end = blocks
                .switch_blocks
                .get(switch_id)
                .map(|switch| switch.end)
                .ok_or_else(|| {
                    "internal: async switch continuation was not initialized".to_string()
                })?;
            let context_control =
                self.push_async_switch_context_control(await_site.outer_index, *switch_id, blocks);
            self.push_break_target(end);
            self.push_scope();
            self.bind_async_switch_previous_locals(previous);
            self.bind_async_switch_guard_for_of(entry_guard.as_ref())?;
            let nested_loop = entry_guard
                .as_ref()
                .filter(|guard| guard.repeat)
                .and_then(|_| {
                    blocks
                        .switch_clause_loop_blocks
                        .get(&(*switch_id, *await_clause))
                        .copied()
                });
            if let Some((condition, bypass)) = nested_loop {
                self.push_loop_control(condition, bypass);
            }
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if nested_loop.is_some() {
                self.pop_loop_control();
            }
            if !self.current_block_terminated() {
                self.emit_async_suspend_dependency(
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    (segment_index + 1) as u64,
                    &await_site.dependency,
                )?;
            }
            self.pop_scope();
            self.pop_break_target();
            if context_control {
                self.pop_loop_control();
            }
            return Ok(());
        }
        if let AsyncAwaitKind::Try {
            before,
            catch_binding,
            catch_type,
            catch_body,
            finally_body,
            ..
        } = &await_site.kind
        {
            blocks
                .try_blocks
                .entry(await_site.outer_index)
                .or_insert_with(|| self.context.append_basic_block(poll, "async.try.recovered"));
            // The statements before the suspension run inside this poll call,
            // so a jump target captured here is still valid when one of them
            // throws. Installing it is what makes the `catch` of a suspending
            // `try` reachable from its synchronous stretch: without it the
            // throw walked past the handler and became an unhandled rejection,
            // with the `catch` sitting right there in the source.
            //
            // The context lives only until the suspension, which is exactly as
            // long as this stack frame does. A later poll call resumes on a
            // different frame, and the rejection of the awaited value is what
            // reaches the `catch` from there.
            let synchronous_catch =
                self.emit_async_synchronous_catch_entry(await_site, catch_await_groups, poll)?;
            if !finally_body.is_empty() {
                self.finally_scopes.push(FinallyScope {
                    body: finally_body.clone(),
                    catches_throw: true,
                    loop_depth: self.loop_stack.len(),
                });
            }
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if !finally_body.is_empty() {
                self.finally_scopes.pop();
            }
            if let Some(entry) = &synchronous_catch {
                let resume = self
                    .context
                    .append_basic_block(poll, "async.sync.try.continue");
                self.end_async_synchronous_catch_stretch(entry);
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(resume).unwrap();
                }
                self.emit_async_synchronous_catch_handler(
                    entry,
                    catch_binding,
                    catch_type,
                    catch_body,
                    finally_body,
                    await_site.outer_index,
                    blocks,
                    poll,
                )?;
                self.builder.position_at_end(resume);
            }
            if self.current_block_terminated() {
                return Ok(());
            }
        }
        if let AsyncAwaitKind::ForOfBody {
            name,
            iterable,
            element_type,
            before,
            first_in_body,
            ..
        } = &await_site.kind
        {
            let (condition, update, after) = if *first_in_body {
                let (data_slot, length_slot, index_slot) = async_for_of_slots
                    .get(&AsyncForOfSlotKey::Statement(await_site.outer_index))
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for...of frame slots are missing".to_string()
                    })?;
                let array = self.emit_expr(iterable)?.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "async.for_of.source.data")
                    .unwrap();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "async.for_of.source.length")
                    .unwrap();
                self.builder.build_store(data_slot, data).unwrap();
                self.builder.build_store(length_slot, length).unwrap();
                self.builder
                    .build_store(index_slot, self.context.i64_type().const_zero())
                    .unwrap();
                let condition = self
                    .context
                    .append_basic_block(poll, "async.for_of.condition");
                let loop_body = self
                    .context
                    .append_basic_block(poll, "async.for_of.selected");
                let update = self.context.append_basic_block(poll, "async.for_of.update");
                let after = self.context.append_basic_block(poll, "async.for_of.after");
                blocks
                    .for_of_blocks
                    .insert(await_site.outer_index, (condition, update, after));
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(condition);
                let index = self
                    .builder
                    .build_load(
                        self.context.i64_type(),
                        index_slot,
                        "async.for_of.condition.index",
                    )
                    .unwrap()
                    .into_int_value();
                let length = self
                    .builder
                    .build_load(
                        self.context.i64_type(),
                        length_slot,
                        "async.for_of.condition.length",
                    )
                    .unwrap()
                    .into_int_value();
                let has_next = self
                    .builder
                    .build_int_compare(
                        inkwell::IntPredicate::ULT,
                        index,
                        length,
                        "async.for_of.has_next",
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(has_next, loop_body, after)
                    .unwrap();
                self.builder.position_at_end(loop_body);
                let data = self
                    .builder
                    .build_load(pointer, data_slot, "async.for_of.data.load")
                    .unwrap()
                    .into_pointer_value();
                let element_pointer = unsafe {
                    self.builder
                        .build_gep(
                            self.llvm_type(element_type),
                            data,
                            &[index],
                            "async.for_of.element.pointer",
                        )
                        .unwrap()
                };
                let element = self
                    .builder
                    .build_load(
                        self.llvm_type(element_type),
                        element_pointer,
                        "async.for_of.element",
                    )
                    .unwrap();
                let (binding_slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                    format!("internal: async for...of binding `{name}` has no frame slot")
                })?;
                self.builder.build_store(binding_slot, element).unwrap();
                self.push_scope();
                self.store_var(name, binding_slot, element_type.clone());
                (condition, update, after)
            } else {
                blocks
                    .for_of_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for...of continuation was not initialized".to_string()
                    })?
            };
            let _ = condition;
            self.push_loop_control(update, after);
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_loop_control();
            if self.current_block_terminated() {
                return Ok(());
            }
        } else if let AsyncAwaitKind::ForBody {
            init,
            cond,
            before,
            first_in_body,
            ..
        } = &await_site.kind
        {
            let (loop_body, update, _condition, after) = if *first_in_body {
                let loop_body = self
                    .context
                    .append_basic_block(poll, "async.for_body.selected");
                let update = self
                    .context
                    .append_basic_block(poll, "async.for_body.update");
                let condition = self
                    .context
                    .append_basic_block(poll, "async.for_body.condition");
                let after = self
                    .context
                    .append_basic_block(poll, "async.for_body.after");
                blocks.for_body_blocks.insert(
                    await_site.outer_index,
                    (loop_body, update, condition, after),
                );
                self.push_scope();
                self.emit_stmt(init, poll)?;
                if self.current_block_terminated() {
                    return Ok(());
                }
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(condition);
                let condition_value = self.emit_condition_value(cond)?;
                self.builder
                    .build_conditional_branch(condition_value, loop_body, after)
                    .unwrap();
                self.builder.position_at_end(loop_body);
                (loop_body, update, condition, after)
            } else {
                blocks
                    .for_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for-body continuation was not initialized".to_string()
                    })?
            };
            let _ = loop_body;
            if *first_in_body {
                self.push_scope();
            }
            self.push_loop_control(update, after);
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_loop_control();
            if self.current_block_terminated() {
                return Ok(());
            }
        } else if let AsyncAwaitKind::DoWhileBody {
            before,
            first_in_body,
            ..
        } = &await_site.kind
        {
            let (_loop_body, condition, after) = if *first_in_body {
                let loop_body = self
                    .context
                    .append_basic_block(poll, "async.do_while_body.selected");
                let condition = self
                    .context
                    .append_basic_block(poll, "async.do_while_body.condition");
                let after = self
                    .context
                    .append_basic_block(poll, "async.do_while_body.after");
                blocks
                    .do_while_body_blocks
                    .insert(await_site.outer_index, (loop_body, condition, after));
                self.builder.build_unconditional_branch(loop_body).unwrap();
                self.builder.position_at_end(loop_body);
                (loop_body, condition, after)
            } else {
                blocks
                    .do_while_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async do/while-body continuation was not initialized".to_string()
                    })?
            };
            if *first_in_body {
                self.push_scope();
            }
            self.push_loop_control(condition, after);
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_loop_control();
            if self.current_block_terminated() {
                return Ok(());
            }
        } else if let AsyncAwaitKind::WhileBody {
            cond,
            before,
            first_in_body,
            ..
        } = &await_site.kind
        {
            let (condition, after) = if *first_in_body {
                let condition = self
                    .context
                    .append_basic_block(poll, "async.while_body.condition");
                let selected = self
                    .context
                    .append_basic_block(poll, "async.while_body.selected");
                let after = self
                    .context
                    .append_basic_block(poll, "async.while_body.after");
                blocks
                    .while_body_blocks
                    .insert(await_site.outer_index, (condition, after));
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(condition);
                let condition_value = self.emit_condition_value(cond)?;
                self.builder
                    .build_conditional_branch(condition_value, selected, after)
                    .unwrap();
                self.builder.position_at_end(selected);
                (condition, after)
            } else {
                blocks
                    .while_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async while-body continuation was not initialized".to_string()
                    })?
            };
            if *first_in_body {
                self.push_scope();
            }
            self.push_loop_control(condition, after);
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_loop_control();
            if self.current_block_terminated() {
                return Ok(());
            }
        } else if let AsyncAwaitKind::IfBranch {
            cond,
            before,
            other,
            await_in_then,
            first_in_branch,
            try_context,
            control_context,
            ..
        } = &await_site.kind
        {
            if *first_in_branch {
                if let Some(context) = control_context {
                    let loop_body = self.context.append_basic_block(poll, "async.control.body");
                    let loop_condition = self
                        .context
                        .append_basic_block(poll, "async.control.condition");
                    let loop_continue = match context {
                        AsyncControlContext::For { .. } | AsyncControlContext::ForOf { .. } => self
                            .context
                            .append_basic_block(poll, "async.control.update"),
                        _ => loop_condition,
                    };
                    let loop_after = self.context.append_basic_block(poll, "async.control.after");
                    blocks.control_body_blocks.insert(
                        await_site.outer_index,
                        (loop_body, loop_continue, loop_condition, loop_after),
                    );
                    self.push_scope();
                    match context {
                        AsyncControlContext::While { condition, .. } => {
                            self.builder
                                .build_unconditional_branch(loop_condition)
                                .unwrap();
                            self.builder.position_at_end(loop_condition);
                            let value = self.emit_expr(condition)?.into_int_value();
                            self.builder
                                .build_conditional_branch(value, loop_body, loop_after)
                                .unwrap();
                        }
                        AsyncControlContext::DoWhile { .. } => {
                            self.builder.build_unconditional_branch(loop_body).unwrap();
                        }
                        AsyncControlContext::For {
                            init, condition, ..
                        } => {
                            self.emit_stmt(init, poll)?;
                            if self.current_block_terminated() {
                                return Ok(());
                            }
                            self.bind_async_frame_locals();
                            self.builder
                                .build_unconditional_branch(loop_condition)
                                .unwrap();
                            self.builder.position_at_end(loop_condition);
                            let value = self.emit_expr(condition)?.into_int_value();
                            self.builder
                                .build_conditional_branch(value, loop_body, loop_after)
                                .unwrap();
                        }
                        AsyncControlContext::ForOf {
                            name,
                            iterable,
                            element_type,
                            ..
                        } => {
                            let (data_slot, length_slot, index_slot) = async_for_of_slots
                                .get(&AsyncForOfSlotKey::Statement(await_site.outer_index))
                                .copied()
                                .ok_or_else(|| {
                                    "internal: async nested for...of frame slots are missing"
                                        .to_string()
                                })?;
                            let array = self.emit_expr(iterable)?.into_struct_value();
                            let data = self
                                .builder
                                .build_extract_value(array, 0, "async.control.for_of.data")
                                .unwrap();
                            let length = self
                                .builder
                                .build_extract_value(array, 1, "async.control.for_of.length")
                                .unwrap();
                            self.builder.build_store(data_slot, data).unwrap();
                            self.builder.build_store(length_slot, length).unwrap();
                            self.builder
                                .build_store(index_slot, self.context.i64_type().const_zero())
                                .unwrap();
                            self.builder
                                .build_unconditional_branch(loop_condition)
                                .unwrap();
                            self.builder.position_at_end(loop_condition);
                            let index = self
                                .builder
                                .build_load(
                                    self.context.i64_type(),
                                    index_slot,
                                    "async.control.for_of.index",
                                )
                                .unwrap()
                                .into_int_value();
                            let length = self
                                .builder
                                .build_load(
                                    self.context.i64_type(),
                                    length_slot,
                                    "async.control.for_of.length",
                                )
                                .unwrap()
                                .into_int_value();
                            let has_next = self
                                .builder
                                .build_int_compare(
                                    inkwell::IntPredicate::ULT,
                                    index,
                                    length,
                                    "async.control.for_of.has_next",
                                )
                                .unwrap();
                            self.builder
                                .build_conditional_branch(has_next, loop_body, loop_after)
                                .unwrap();
                            self.builder.position_at_end(loop_body);
                            let data = self
                                .builder
                                .build_load(pointer, data_slot, "async.control.for_of.data.load")
                                .unwrap()
                                .into_pointer_value();
                            let element_pointer = unsafe {
                                self.builder
                                    .build_gep(
                                        self.llvm_type(element_type),
                                        data,
                                        &[index],
                                        "async.control.for_of.element.pointer",
                                    )
                                    .unwrap()
                            };
                            let element = self
                                .builder
                                .build_load(
                                    self.llvm_type(element_type),
                                    element_pointer,
                                    "async.control.for_of.element",
                                )
                                .unwrap();
                            let (binding_slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                                format!("internal: async nested for...of binding `{name}` has no frame slot")
                            })?;
                            self.builder.build_store(binding_slot, element).unwrap();
                            self.store_var(name, binding_slot, element_type.clone());
                        }
                        AsyncControlContext::Block { .. }
                        | AsyncControlContext::If { .. }
                        | AsyncControlContext::Try { .. } => {
                            unreachable!(
                                "legacy async control context cannot contain blocks or ifs"
                            )
                        }
                    }
                    self.builder.position_at_end(loop_body);
                    self.push_loop_control(loop_continue, loop_after);
                    let outer_before = match context {
                        AsyncControlContext::While { before, .. }
                        | AsyncControlContext::DoWhile { before, .. }
                        | AsyncControlContext::For { before, .. }
                        | AsyncControlContext::ForOf { before, .. } => before,
                        AsyncControlContext::Block { .. }
                        | AsyncControlContext::If { .. }
                        | AsyncControlContext::Try { .. } => {
                            unreachable!(
                                "legacy async control context cannot contain blocks or ifs"
                            )
                        }
                    };
                    for statement in outer_before {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.pop_loop_control();
                    if self.current_block_terminated() {
                        return Ok(());
                    }
                }
                let selected = self.context.append_basic_block(poll, "async.if.selected");
                let alternative = self
                    .context
                    .append_basic_block(poll, "async.if.alternative");
                let join = self.context.append_basic_block(poll, "async.if.after");
                blocks.if_blocks.insert(await_site.outer_index, join);
                if try_context.is_some() {
                    let recovered = finally_await_groups
                        .iter()
                        .any(|group| group.outer_index == await_site.outer_index)
                        .then(|| self.context.append_basic_block(poll, "async.try.recovered"))
                        .unwrap_or(join);
                    blocks.try_blocks.insert(await_site.outer_index, recovered);
                }
                let condition = self.emit_condition_value(cond)?;
                let (then_block, else_block) = if *await_in_then {
                    (selected, alternative)
                } else {
                    (alternative, selected)
                };
                self.builder
                    .build_conditional_branch(condition, then_block, else_block)
                    .unwrap();
                self.builder.position_at_end(alternative);
                self.push_scope();
                // The branch without the suspension is the `else` when the
                // `await` is in the `then`, and the `then` otherwise.
                self.apply_condition_narrowing(cond, !*await_in_then);
                if control_context.is_some() {
                    let (_, condition, _, after) = blocks
                        .control_body_blocks
                        .get(&await_site.outer_index)
                        .copied()
                        .ok_or_else(|| {
                            "internal: async nested control continuation was not initialized"
                                .to_string()
                        })?;
                    self.push_loop_control(condition, after);
                }
                for statement in other {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if control_context.is_some() {
                    self.pop_loop_control();
                }
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(join).unwrap();
                }
                self.builder.position_at_end(selected);
            }
            if *first_in_branch {
                self.push_scope();
                // The branch that suspends: the `then` when the `await` is
                // there, the `else` otherwise.
                self.apply_condition_narrowing(cond, *await_in_then);
            }
            if control_context.is_some() {
                let (_, condition, _, after) = blocks
                    .control_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async nested control continuation was not initialized"
                            .to_string()
                    })?;
                self.push_loop_control(condition, after);
            }
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if control_context.is_some() {
                self.pop_loop_control();
            }
            if self.current_block_terminated() {
                return Ok(());
            }
        } else if let AsyncAwaitKind::IfBothBranches {
            contexts,
            enter_depth,
            if_id,
            cond,
            first_in_if,
            try_context,
            ..
        } = &await_site.kind
        {
            if !first_in_if {
                return Ok(());
            }
            if *enter_depth < contexts.len() {
                self.begin_recursive_control_path_from(
                    await_site.outer_index,
                    contexts,
                    *enter_depth,
                    await_sites,
                    catch_await_groups,
                    finally_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                )?;
            }
            let then_entry = self.context.append_basic_block(poll, "async.if.selected");
            let else_entry = self
                .context
                .append_basic_block(poll, "async.if.alternative");
            let join = self.context.append_basic_block(poll, "async.if.after");
            blocks.if_branch_path_blocks.insert(*if_id, join);
            if try_context.is_some() {
                let recovered = finally_await_groups
                    .iter()
                    .any(|group| group.outer_index == await_site.outer_index)
                    .then(|| self.context.append_basic_block(poll, "async.try.recovered"))
                    .unwrap_or(join);
                blocks.try_blocks.insert(await_site.outer_index, recovered);
            }
            let condition = self.emit_condition_value(cond)?;
            self.builder
                .build_conditional_branch(condition, then_entry, else_entry)
                .unwrap();
            // Each path enters its own first state. This permits an arbitrary
            // number of suspensions and unrelated payload types in either branch.
            for (entry, selected_then) in [(then_entry, true), (else_entry, false)] {
                let (site_state, selected_site) = await_sites
                    .iter()
                    .enumerate()
                    .find(|(_, candidate)| {
                        matches!(
                            candidate.kind,
                            AsyncAwaitKind::IfBothBranches {
                                if_id: candidate_id,
                                in_then,
                                first_in_branch: true,
                                ..
                            } if candidate_id == *if_id && in_then == selected_then
                        )
                    })
                    .map(|(index, site)| (index + 1, site))
                    .ok_or_else(|| {
                        "internal: async branch has no initial continuation state".to_string()
                    })?;
                let AsyncAwaitKind::IfBothBranches { before, .. } = &selected_site.kind else {
                    unreachable!()
                };
                self.builder.position_at_end(entry);
                self.push_scope();
                for statement in before {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if !self.current_block_terminated() {
                    self.emit_async_suspend_dependency(
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        site_state as u64,
                        &selected_site.dependency,
                    )?;
                }
                self.pop_scope();
            }
            return Ok(());
        } else if let AsyncAwaitKind::DoWhileCondition {
            body, condition, ..
        } = &await_site.kind
        {
            let loop_body = self.context.append_basic_block(poll, "async.do_while.body");
            let schedule = self
                .context
                .append_basic_block(poll, "async.do_while.schedule");
            let after = condition
                .as_ref()
                .filter(|condition| condition.guard.is_some())
                .and_then(|_| blocks.expression_guard_blocks.get(&segment_index).copied())
                .unwrap_or_else(|| {
                    self.context
                        .append_basic_block(poll, "async.do_while.after")
                });
            blocks
                .loop_blocks
                .insert(segment_index, (loop_body, schedule, after));
            self.builder.build_unconditional_branch(loop_body).unwrap();
            self.builder.position_at_end(loop_body);
            self.push_scope();
            self.push_loop_control(schedule, after);
            for statement in body {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_loop_control();
            self.pop_scope();
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(schedule).unwrap();
            }
            self.builder.position_at_end(schedule);
        } else if let AsyncAwaitKind::ForCondition {
            init, condition, ..
        } = &await_site.kind
        {
            let loop_body = self.context.append_basic_block(poll, "async.for.body");
            let update = self.context.append_basic_block(poll, "async.for.update");
            let schedule = self.context.append_basic_block(poll, "async.for.schedule");
            let after = condition
                .as_ref()
                .filter(|condition| condition.guard.is_some())
                .and_then(|_| blocks.expression_guard_blocks.get(&segment_index).copied())
                .unwrap_or_else(|| self.context.append_basic_block(poll, "async.for.after"));
            blocks
                .for_blocks
                .insert(segment_index, (loop_body, update, schedule, after));
            self.push_scope();
            self.emit_stmt(init, poll)?;
            if self.current_block_terminated() {
                return Ok(());
            }
            self.builder.build_unconditional_branch(schedule).unwrap();
            self.builder.position_at_end(schedule);
        }
        if let AsyncAwaitKind::Expression { prefixes, .. } = &await_site.kind {
            for (prefix, prefix_type) in prefixes {
                if self
                    .async_await_values
                    .last()
                    .is_some_and(|values| values.contains_key(&prefix.span))
                {
                    continue;
                }
                let value = self.emit_expr_as(prefix, prefix_type)?;
                let slot = *async_expression_slots.get(&prefix.span).ok_or_else(|| {
                    "internal: async evaluation prefix has no frame slot".to_string()
                })?;
                self.builder.build_store(slot, value).unwrap();
                self.async_await_values
                    .last_mut()
                    .unwrap()
                    .insert(prefix.span, (slot, prefix_type.clone()));
            }
        }
        if let AsyncAwaitKind::Expression {
            statement,
            span,
            ty,
            guard: Some(guard),
            ..
        } = &await_site.kind
        {
            let schedule = self
                .context
                .append_basic_block(poll, "async.expression.guard.schedule");
            let bypass = self
                .context
                .append_basic_block(poll, "async.expression.guard.bypass");
            let join = self
                .context
                .append_basic_block(poll, "async.expression.guard.after");
            blocks.expression_guard_blocks.insert(segment_index, join);
            let condition = match &guard.kind {
                AsyncExpressionGuardKind::Boolean { .. } => {
                    self.emit_condition_value(&guard.condition)?
                }
                AsyncExpressionGuardKind::Optional { .. } => {
                    let value = self.emit_expr(&guard.condition)?.into_pointer_value();
                    self.builder
                        .build_is_null(value, "async.expression.guard.is_null")
                        .unwrap()
                }
            };
            let schedule_when_true = match &guard.kind {
                AsyncExpressionGuardKind::Boolean { schedule_when_true } => *schedule_when_true,
                AsyncExpressionGuardKind::Optional { schedule_when_null } => *schedule_when_null,
            };
            let (then_block, else_block) = if schedule_when_true {
                (schedule, bypass)
            } else {
                (bypass, schedule)
            };
            self.builder
                .build_conditional_branch(condition, then_block, else_block)
                .unwrap();
            self.builder.position_at_end(bypass);
            let await_slot = *async_expression_slots.get(span).ok_or_else(|| {
                "internal: guarded async expression has no payload slot".to_string()
            })?;
            self.async_await_values
                .last_mut()
                .unwrap()
                .insert(*span, (await_slot, ty.clone()));
            self.emit_stmt(statement, poll)?;
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(join).unwrap();
            }
            self.builder.position_at_end(schedule);
        }
        let loop_guard = match &await_site.kind {
            AsyncAwaitKind::WhileCondition {
                condition: Some(condition),
                ..
            }
            | AsyncAwaitKind::DoWhileCondition {
                condition: Some(condition),
                ..
            }
            | AsyncAwaitKind::ForCondition {
                condition: Some(condition),
                ..
            } => condition.guard.as_ref(),
            _ => None,
        };
        if let Some(guard) = loop_guard {
            let schedule = self
                .context
                .append_basic_block(poll, "async.loop.guard.schedule");
            let after = blocks
                .expression_guard_blocks
                .get(&segment_index)
                .copied()
                .ok_or_else(|| "internal: guarded async loop has no exit block".to_string())?;
            let condition = self.emit_condition_value(guard)?;
            self.builder
                .build_conditional_branch(condition, schedule, after)
                .unwrap();
            self.builder.position_at_end(schedule);
        }
        self.emit_async_suspend_dependency(
            poll,
            frame_type,
            frame,
            state_pointer,
            (segment_index + 1) as u64,
            &await_site.dependency,
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_catch_resume(
        &mut self,
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        catch_resume_blocks: &[BasicBlock<'ctx>],
        blocks: &AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_result: PointerValue<'ctx>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let mut catch_block_index = 0usize;
        for group in catch_await_groups {
            let (error_slot, error_type) = self
                .async_frame_slot(&group.storage_name)
                .ok_or_else(|| "internal: async catch error has no frame slot".to_string())?;
            let recovered = if let Some(try_id) = group.recursive_try_id {
                blocks
                    .recursive_try_blocks
                    .get(&try_id)
                    .copied()
                    .ok_or_else(|| {
                        "internal: recursive async catch continuation has no try merge block"
                            .to_string()
                    })?
            } else {
                blocks
                    .try_blocks
                    .get(&group.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async catch continuation has no try merge block".to_string()
                    })?
            };
            let recursive_loop_control = group.recursive_try_depth.and_then(|try_depth| {
                blocks
                    .recursive_control_blocks
                    .iter()
                    .filter_map(|(&(candidate_outer, depth), block)| {
                        if candidate_outer != group.outer_index || depth >= try_depth {
                            return None;
                        }
                        let AsyncRecursiveControlBlocks::Loop {
                            continue_target,
                            after,
                            finally_depth,
                            ..
                        } = block
                        else {
                            return None;
                        };
                        Some((depth, *continue_target, *after, *finally_depth))
                    })
                    .max_by_key(|(depth, _, _, _)| *depth)
                    .map(|(_, continue_target, after, finally_depth)| {
                        (continue_target, after, finally_depth)
                    })
            });
            for (site_index, site) in group.sites.iter().enumerate() {
                self.builder
                    .position_at_end(catch_resume_blocks[catch_block_index]);
                catch_block_index += 1;
                self.push_scope();
                if let Some((continue_target, after, finally_depth)) = recursive_loop_control {
                    self.push_loop_control_with_finally_depth(
                        continue_target,
                        after,
                        finally_depth,
                    );
                }
                self.store_var(&group.catch_binding, error_slot, group.catch_type.clone());
                let dependency_pointer = self
                    .builder
                    .build_struct_gep(frame_type, frame, 1, "async.frame.dependency")
                    .unwrap();
                let dependency = self
                    .builder
                    .build_load(pointer, dependency_pointer, "async.catch.dependency")
                    .unwrap()
                    .into_pointer_value();
                let promise_state = self.declare_libc_fn(
                    "tyrus_promise_state",
                    &[pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                let state = self
                    .builder
                    .build_call(promise_state, &[dependency.into()], "async.catch.state")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                let fulfilled = self
                    .context
                    .append_basic_block(poll, "async.catch.fulfilled");
                let failed = self.context.append_basic_block(poll, "async.catch.failed");
                let is_fulfilled = self
                    .builder
                    .build_int_compare(
                        inkwell::IntPredicate::EQ,
                        state,
                        self.context.i32_type().const_int(1, false),
                        "async.catch.is_fulfilled",
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(is_fulfilled, fulfilled, failed)
                    .unwrap();

                let promise_free =
                    self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
                self.builder.position_at_end(failed);
                self.clear_async_frame_local_before_store(
                    poll,
                    &group.storage_name,
                    error_slot,
                    &error_type,
                )?;
                self.builder
                    .build_store(error_slot, self.llvm_type(&error_type).const_zero())
                    .unwrap();
                for statement in &group.finally_body {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if !self.current_block_terminated() {
                    if let Some(finally_group) = finally_await_groups.iter().find(|candidate| {
                        candidate.recursive_try_id == group.recursive_try_id
                            && candidate.outer_index == group.outer_index
                    }) {
                        let preceding = finally_await_groups
                            .iter()
                            .take_while(|candidate| {
                                candidate.mode_storage != finally_group.mode_storage
                            })
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let finally_state =
                            await_sites.len() + catch_resume_blocks.len() + preceding + 1;
                        self.emit_async_begin_finally(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            finally_state as u64,
                            finally_group,
                            Some(dependency),
                        )?;
                    } else {
                        let propagate = self.declare_libc_fn(
                            "tyrus_promise_propagate_failure",
                            &[pointer.into(), pointer.into()],
                            Some(self.context.i32_type().into()),
                        );
                        self.builder
                            .build_call(
                                propagate,
                                &[dependency.into(), async_result.into()],
                                "async.catch.propagate",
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
                    }
                }

                self.builder.position_at_end(fulfilled);
                let payload_type = self
                    .expr_type_hint(&site.dependency)
                    .and_then(|promise| {
                        promise_payload_type(transparent_codegen_type(&promise)).cloned()
                    })
                    .map(|ty| self.resolve_type(&ty))
                    .unwrap_or(Type::Void);
                match &site.action {
                    AsyncNestedAwaitAction::Discard => {
                        let await_ready = self.declare_libc_fn(
                            "tyrus_promise_await",
                            &[pointer.into()],
                            Some(pointer.into()),
                        );
                        self.builder
                            .build_call(await_ready, &[dependency.into()], "async.catch.ready")
                            .unwrap();
                        self.builder
                            .build_call(promise_free, &[dependency.into()], "")
                            .unwrap();
                        self.builder
                            .build_store(dependency_pointer, pointer.const_null())
                            .unwrap();
                    }
                    action => {
                        let take = self.declare_libc_fn(
                            "tyrus_promise_take_value",
                            &[pointer.into()],
                            Some(pointer.into()),
                        );
                        let payload = self
                            .builder
                            .build_call(take, &[dependency.into()], "async.catch.take")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap()
                            .into_pointer_value();
                        let value = self
                            .builder
                            .build_load(
                                self.llvm_type(&payload_type),
                                payload,
                                "async.catch.payload",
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
                            .build_call(free, &[payload.into()], "")
                            .unwrap();
                        self.store_async_nested_await_action(poll, action, value, &payload_type)?;
                    }
                }
                if !group.finally_body.is_empty() {
                    self.finally_scopes.push(FinallyScope {
                        body: group.finally_body.clone(),
                        catches_throw: true,
                        loop_depth: self.loop_stack.len(),
                    });
                }
                let completion_scope = finally_await_groups
                    .iter()
                    .find(|candidate| {
                        candidate.recursive_try_id == group.recursive_try_id
                            && candidate.outer_index == group.outer_index
                    })
                    .and_then(|finally_group| {
                        finally_group
                            .completion
                            .as_ref()
                            .map(|completion| (finally_group, completion))
                    })
                    .map(|(finally_group, completion)| {
                        let completion_blocks = blocks
                            .finally_completion_blocks
                            .get(&finally_group.mode_storage)
                            .copied()
                            .ok_or_else(|| {
                                "internal: async catch completion blocks are missing".to_string()
                            })?;
                        let (mode_slot, _) = self
                            .async_frame_slot(&completion.mode_storage)
                            .ok_or_else(|| {
                                "internal: async catch completion mode has no frame slot"
                                    .to_string()
                            })?;
                        let (throw_slot, _) = self
                            .async_frame_slot(&completion.throw_storage)
                            .ok_or_else(|| {
                                "internal: async catch completion throw has no frame slot"
                                    .to_string()
                            })?;
                        let return_slot = self
                            .async_frame_slot(&completion.return_storage)
                            .map(|(slot, ty)| (slot, self.resolve_type(&ty)));
                        let return_storage = return_slot
                            .is_some()
                            .then(|| completion.return_storage.clone());
                        Ok::<_, String>(AsyncFinallyCompletionScope {
                            mode_slot,
                            return_slot,
                            return_storage,
                            entry: completion_blocks.entry,
                            throw_entry: None,
                            throw_storage: completion.throw_storage.clone(),
                            break_target: None,
                            continue_target: None,
                            throw_slot,
                            intercept_throw: true,
                        })
                    })
                    .transpose()?;
                if let Some(completion_scope) = completion_scope.as_ref() {
                    self.async_finally_completion_scopes
                        .push(completion_scope.clone());
                }
                let statements = if site.final_in_catch {
                    &site.after
                } else {
                    &group.sites[site_index + 1].before
                };
                self.async_catch_cleanup_scopes
                    .push(AsyncCatchCleanupScope {
                        slot: error_slot,
                        ty: error_type.clone(),
                        binding: group.catch_binding.clone(),
                        storage_name: group.storage_name.clone(),
                        break_depth: self.break_targets.len(),
                        loop_depth: self.loop_stack.len(),
                        transferred: false,
                    });
                for statement in statements {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.async_catch_cleanup_scopes.pop();
                if !group.finally_body.is_empty() {
                    self.finally_scopes.pop();
                }
                if completion_scope.is_some() {
                    self.async_finally_completion_scopes.pop();
                }
                if !self.current_block_terminated() {
                    if site.final_in_catch {
                        self.clear_async_frame_local_before_store(
                            poll,
                            &group.storage_name,
                            error_slot,
                            &error_type,
                        )?;
                        self.builder
                            .build_store(error_slot, self.llvm_type(&error_type).const_zero())
                            .unwrap();
                        if !group.finally_at_recovered {
                            for statement in &group.finally_body {
                                if self.current_block_terminated() {
                                    break;
                                }
                                self.emit_stmt(statement, poll)?;
                            }
                        }
                        if !self.current_block_terminated() {
                            if let Some(finally_group) =
                                finally_await_groups.iter().find(|candidate| {
                                    candidate.recursive_try_id == group.recursive_try_id
                                        && candidate.outer_index == group.outer_index
                                })
                            {
                                let preceding = finally_await_groups
                                    .iter()
                                    .take_while(|candidate| {
                                        candidate.mode_storage != finally_group.mode_storage
                                    })
                                    .map(|candidate| candidate.sites.len())
                                    .sum::<usize>();
                                let finally_state =
                                    await_sites.len() + catch_resume_blocks.len() + preceding + 1;
                                self.emit_async_begin_finally(
                                    poll,
                                    frame_type,
                                    frame,
                                    state_pointer,
                                    finally_state as u64,
                                    finally_group,
                                    None,
                                )?;
                            } else {
                                self.builder.build_unconditional_branch(recovered).unwrap();
                            }
                        }
                    } else {
                        let preceding = catch_await_groups
                            .iter()
                            .take_while(|candidate| candidate.storage_name != group.storage_name)
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let next_state = await_sites.len() + preceding + site_index + 2;
                        self.emit_async_suspend_dependency(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            next_state as u64,
                            &group.sites[site_index + 1].dependency,
                        )?;
                    }
                }
                if recursive_loop_control.is_some() {
                    self.pop_loop_control();
                }
                self.pop_scope();
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_finally_resume(
        &mut self,
        await_sites: &[AsyncAwaitSite],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        catch_resume_blocks: &[BasicBlock<'ctx>],
        finally_resume_blocks: &[BasicBlock<'ctx>],
        blocks: &AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_result: PointerValue<'ctx>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let mut finally_block_index = 0usize;
        for group in finally_await_groups {
            let (mode_slot, _) = self
                .async_frame_slot(&group.mode_storage)
                .ok_or_else(|| "internal: async finally mode has no frame slot".to_string())?;
            let (failure_slot, _) = self
                .async_frame_slot(&group.failure_storage)
                .ok_or_else(|| "internal: async finally failure has no frame slot".to_string())?;
            let recovered = if let Some(try_id) = group.recursive_try_id {
                blocks
                    .recursive_try_blocks
                    .get(&try_id)
                    .copied()
                    .ok_or_else(|| {
                        "internal: recursive async finally continuation has no try merge block"
                            .to_string()
                    })?
            } else {
                blocks
                    .try_blocks
                    .get(&group.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async finally continuation has no try merge block".to_string()
                    })?
            };
            for (site_index, site) in group.sites.iter().enumerate() {
                self.builder
                    .position_at_end(finally_resume_blocks[finally_block_index]);
                finally_block_index += 1;
                let dependency_pointer = self
                    .builder
                    .build_struct_gep(frame_type, frame, 1, "async.frame.dependency")
                    .unwrap();
                let dependency = self
                    .builder
                    .build_load(pointer, dependency_pointer, "async.finally.dependency")
                    .unwrap()
                    .into_pointer_value();
                let promise_state = self.declare_libc_fn(
                    "tyrus_promise_state",
                    &[pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                let state = self
                    .builder
                    .build_call(promise_state, &[dependency.into()], "async.finally.state")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                let fulfilled = self
                    .context
                    .append_basic_block(poll, "async.finally.fulfilled");
                let failed = self
                    .context
                    .append_basic_block(poll, "async.finally.failed");
                let is_fulfilled = self
                    .builder
                    .build_int_compare(
                        inkwell::IntPredicate::EQ,
                        state,
                        self.context.i32_type().const_int(1, false),
                        "async.finally.is_fulfilled",
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(is_fulfilled, fulfilled, failed)
                    .unwrap();

                let promise_free =
                    self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
                self.builder.position_at_end(failed);
                let pending_failure = self
                    .builder
                    .build_load(pointer, failure_slot, "async.finally.pending.failure")
                    .unwrap()
                    .into_pointer_value();
                let pending_present = self
                    .builder
                    .build_is_not_null(pending_failure, "async.finally.pending.present")
                    .unwrap();
                let release_pending = self
                    .context
                    .append_basic_block(poll, "async.finally.release.pending");
                let propagate_finally = self
                    .context
                    .append_basic_block(poll, "async.finally.propagate.failure");
                self.builder
                    .build_conditional_branch(pending_present, release_pending, propagate_finally)
                    .unwrap();
                self.builder.position_at_end(release_pending);
                self.builder
                    .build_call(promise_free, &[pending_failure.into()], "")
                    .unwrap();
                self.builder
                    .build_store(failure_slot, pointer.const_null())
                    .unwrap();
                self.builder
                    .build_unconditional_branch(propagate_finally)
                    .unwrap();
                self.builder.position_at_end(propagate_finally);
                let propagate = self.declare_libc_fn(
                    "tyrus_promise_propagate_failure",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        propagate,
                        &[dependency.into(), async_result.into()],
                        "async.finally.propagate",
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

                self.builder.position_at_end(fulfilled);
                let payload_type = self
                    .expr_type_hint(&site.dependency)
                    .and_then(|promise| {
                        promise_payload_type(transparent_codegen_type(&promise)).cloned()
                    })
                    .map(|ty| self.resolve_type(&ty))
                    .unwrap_or(Type::Void);
                match &site.action {
                    AsyncNestedAwaitAction::Discard => {
                        let await_ready = self.declare_libc_fn(
                            "tyrus_promise_await",
                            &[pointer.into()],
                            Some(pointer.into()),
                        );
                        self.builder
                            .build_call(await_ready, &[dependency.into()], "async.finally.ready")
                            .unwrap();
                        self.builder
                            .build_call(promise_free, &[dependency.into()], "")
                            .unwrap();
                        self.builder
                            .build_store(dependency_pointer, pointer.const_null())
                            .unwrap();
                    }
                    action => {
                        let take = self.declare_libc_fn(
                            "tyrus_promise_take_value",
                            &[pointer.into()],
                            Some(pointer.into()),
                        );
                        let payload = self
                            .builder
                            .build_call(take, &[dependency.into()], "async.finally.take")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap()
                            .into_pointer_value();
                        let value = self
                            .builder
                            .build_load(
                                self.llvm_type(&payload_type),
                                payload,
                                "async.finally.payload",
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
                            .build_call(free, &[payload.into()], "")
                            .unwrap();
                        self.store_async_nested_await_action(poll, action, value, &payload_type)?;
                    }
                }
                let statements = if site.final_in_finally {
                    &site.after
                } else {
                    &group.sites[site_index + 1].before
                };
                for statement in statements {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if self.current_block_terminated() {
                    continue;
                }
                if site.final_in_finally {
                    let mode = self
                        .builder
                        .build_load(self.context.i32_type(), mode_slot, "async.finally.mode")
                        .unwrap()
                        .into_int_value();
                    let has_failure = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::EQ,
                            mode,
                            self.context.i32_type().const_int(1, false),
                            "async.finally.has.failure",
                        )
                        .unwrap();
                    let propagate_pending = self
                        .context
                        .append_basic_block(poll, "async.finally.propagate.pending");
                    let completed = group.completion.as_ref().map(|_| {
                        self.context
                            .append_basic_block(poll, "async.switch.finally.completion.dispatch")
                    });
                    self.builder
                        .build_conditional_branch(
                            has_failure,
                            propagate_pending,
                            completed.unwrap_or(recovered),
                        )
                        .unwrap();
                    self.builder.position_at_end(propagate_pending);
                    let pending_failure = self
                        .builder
                        .build_load(pointer, failure_slot, "async.finally.pending.failure")
                        .unwrap()
                        .into_pointer_value();
                    self.builder
                        .build_call(
                            propagate,
                            &[pending_failure.into(), async_result.into()],
                            "async.finally.propagate.pending",
                        )
                        .unwrap();
                    self.builder
                        .build_call(promise_free, &[pending_failure.into()], "")
                        .unwrap();
                    self.builder
                        .build_store(failure_slot, pointer.const_null())
                        .unwrap();
                    self.builder
                        .build_return(Some(&self.context.i32_type().const_int(1, false)))
                        .unwrap();
                    if let (Some(completion), Some(completed)) = (&group.completion, completed) {
                        self.builder.position_at_end(completed);
                        let (completion_mode_slot, _) = self
                            .async_frame_slot(&completion.mode_storage)
                            .ok_or_else(|| {
                                "internal: async switch finally completion mode has no frame slot"
                                    .to_string()
                            })?;
                        let completion_mode = self
                            .builder
                            .build_load(
                                self.context.i32_type(),
                                completion_mode_slot,
                                "async.switch.finally.completion.mode",
                            )
                            .unwrap()
                            .into_int_value();
                        let return_block = self
                            .context
                            .append_basic_block(poll, "async.switch.finally.completion.return");
                        let transfer_block = self
                            .context
                            .append_basic_block(poll, "async.switch.finally.completion.transfer");
                        let is_return = self
                            .builder
                            .build_int_compare(
                                inkwell::IntPredicate::EQ,
                                completion_mode,
                                self.context.i32_type().const_int(2, false),
                                "async.switch.finally.completion.is_return",
                            )
                            .unwrap();
                        self.builder
                            .build_conditional_branch(is_return, return_block, transfer_block)
                            .unwrap();
                        self.builder.position_at_end(return_block);
                        if let Some((return_slot, return_type)) = self
                            .async_frame_slot(&completion.return_storage)
                            .map(|(slot, ty)| (slot, self.resolve_type(&ty)))
                        {
                            let value = self
                                .builder
                                .build_load(
                                    self.llvm_type(&return_type),
                                    return_slot,
                                    "async.switch.finally.return.value",
                                )
                                .unwrap();
                            self.builder
                                .build_store(return_slot, self.llvm_type(&return_type).const_zero())
                                .unwrap();
                            self.mark_async_frame_value_initialized(
                                &completion.return_storage,
                                false,
                            );
                            self.emit_async_transferred_value_ready(
                                async_result,
                                value,
                                &return_type,
                            );
                        } else {
                            self.emit_async_void_ready(async_result);
                        }
                        self.builder.position_at_end(transfer_block);
                        let break_dispatch = self
                            .context
                            .append_basic_block(poll, "async.switch.finally.completion.break");
                        let continue_dispatch = self
                            .context
                            .append_basic_block(poll, "async.switch.finally.completion.continue");
                        let throw_dispatch = self
                            .context
                            .append_basic_block(poll, "async.switch.finally.completion.throw");
                        let is_break = self
                            .builder
                            .build_int_compare(
                                inkwell::IntPredicate::EQ,
                                completion_mode,
                                self.context.i32_type().const_int(3, false),
                                "async.switch.finally.completion.is_break",
                            )
                            .unwrap();
                        self.builder
                            .build_conditional_branch(is_break, break_dispatch, continue_dispatch)
                            .unwrap();
                        let completion_blocks = blocks
                            .finally_completion_blocks
                            .get(&group.mode_storage)
                            .copied()
                            .ok_or_else(|| {
                                "internal: async switch finally completion blocks are missing"
                                    .to_string()
                            })?;
                        self.builder.position_at_end(break_dispatch);
                        self.builder
                            .build_unconditional_branch(
                                completion_blocks
                                    .break_target
                                    .unwrap_or(completion_blocks.normal),
                            )
                            .unwrap();
                        self.builder.position_at_end(continue_dispatch);
                        let is_continue = self
                            .builder
                            .build_int_compare(
                                inkwell::IntPredicate::EQ,
                                completion_mode,
                                self.context.i32_type().const_int(4, false),
                                "async.switch.finally.completion.is_continue",
                            )
                            .unwrap();
                        self.builder
                            .build_conditional_branch(
                                is_continue,
                                completion_blocks
                                    .continue_target
                                    .unwrap_or(completion_blocks.normal),
                                throw_dispatch,
                            )
                            .unwrap();
                        self.builder.position_at_end(throw_dispatch);
                        let is_throw = self
                            .builder
                            .build_int_compare(
                                inkwell::IntPredicate::EQ,
                                completion_mode,
                                self.context.i32_type().const_int(5, false),
                                "async.switch.finally.completion.is_throw",
                            )
                            .unwrap();
                        let throw_value = self.context.append_basic_block(
                            poll,
                            "async.switch.finally.completion.throw.value",
                        );
                        self.builder
                            .build_conditional_branch(
                                is_throw,
                                throw_value,
                                completion_blocks.normal,
                            )
                            .unwrap();
                        self.builder.position_at_end(throw_value);
                        let (throw_slot, _) = self
                            .async_frame_slot(&completion.throw_storage)
                            .ok_or_else(|| {
                                "internal: async switch finally completion throw has no frame slot"
                                    .to_string()
                            })?;
                        let message = self
                            .builder
                            .build_load(
                                self.string_abi_type(),
                                throw_slot,
                                "async.switch.finally.throw.value",
                            )
                            .unwrap();
                        let reject = self.declare_libc_fn(
                            "tyrus_promise_reject_pending",
                            &[pointer.into(), self.string_abi_type()],
                            Some(self.context.i32_type().into()),
                        );
                        self.builder
                            .build_call(
                                reject,
                                &[async_result.into(), message.into()],
                                "async.switch.finally.throw.reject",
                            )
                            .unwrap();
                        self.emit_string_release(message.into_struct_value())?;
                        self.builder
                            .build_store(throw_slot, self.null_string())
                            .unwrap();
                        self.mark_async_frame_value_initialized(&completion.throw_storage, false);
                        self.builder
                            .build_return(Some(&self.context.i32_type().const_int(1, false)))
                            .unwrap();
                    }
                } else {
                    let preceding = finally_await_groups
                        .iter()
                        .take_while(|candidate| candidate.mode_storage != group.mode_storage)
                        .map(|candidate| candidate.sites.len())
                        .sum::<usize>();
                    let next_state =
                        await_sites.len() + catch_resume_blocks.len() + preceding + site_index + 2;
                    self.emit_async_suspend_dependency(
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        next_state as u64,
                        &group.sites[site_index + 1].dependency,
                    )?;
                }
            }
        }
        Ok(())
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
        let lowered_body = self.lower_async_onfail_body(body, &payload_type)?;
        let body = lowered_body.as_slice();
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
                    format!("__tyrus_async_param_{index}")
                }
            };
            let supported = match &param.pattern {
                ParamPattern::Array(_) => {
                    matches!(transparent_codegen_type(&param_type), Type::Array(element) if element.is_copy() || self.async_owned_value_supported(element))
                }
                ParamPattern::Object(_) => self.async_frame_object(&param_type),
                ParamPattern::Name(_) => {
                    param_type.is_copy()
                        || async_promise_handle(&param_type)
                        || async_http_reply_handle(&param_type)
                        || self.async_owned_value_supported(&param_type)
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
            });
        }

        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let poll_type = self
            .context
            .i32_type()
            .fn_type(&[pointer.into(), pointer.into(), pointer.into()], false);
        let poll = self
            .module
            .add_function(&format!("__tyrus_async_poll_{name}"), poll_type, None);
        let poll_entry = self.context.append_basic_block(poll, "entry");
        self.builder.position_at_end(poll_entry);
        self.push_scope();
        self.return_types.push(payload_type.clone());
        let async_result = poll.get_nth_param(1).unwrap().into_pointer_value();
        self.async_results.push(async_result);
        self.async_await_values.push(HashMap::new());
        // The scan below runs before a single statement is emitted, so no local has
        // a slot yet: without these types an `await` on a local declared earlier in
        // the body would go unrecognized and reach `emit_expr` as a bare `Await`.
        let previous_prescan = std::mem::take(&mut self.async_prescan_types);
        for parameter in &frame_params {
            self.async_prescan_types
                .insert(parameter.storage_name.clone(), parameter.ty.clone());
        }
        self.prescan_async_local_types(body);
        for statement in body {
            if let StmtKind::TryCatch {
                catch_binding,
                catch_type,
                catch_type_span: _,
                ..
            } = statement.kind()
            {
                self.async_prescan_types
                    .insert(catch_binding.clone(), catch_type.clone());
            }
        }
        let await_sites = self.collect_async_await_sites(body);
        let catch_await_groups = self.collect_async_catch_await_groups(body, &await_sites);
        let finally_await_groups = self.collect_async_finally_await_groups(body, &await_sites);
        let mut frame_locals = Vec::new();
        let last_suspending_outer = await_sites
            .last()
            .map(|site| site.outer_index)
            .into_iter()
            .chain(catch_await_groups.iter().map(|group| group.outer_index))
            .chain(finally_await_groups.iter().map(|group| group.outer_index))
            .max();
        {
            let mut frame_candidates: Vec<(&Stmt, bool)> = Vec::new();
            let preserved_end = if let Some(last_suspending_outer) = last_suspending_outer {
                for statement in &body[..=last_suspending_outer] {
                    frame_candidates.push((statement, false));
                    let mut nested = Vec::new();
                    collect_nested_async_statements(statement, &mut nested);
                    frame_candidates.extend(nested.into_iter().map(|statement| (statement, false)));
                }
                last_suspending_outer + 1
            } else {
                0
            };
            for statement in &body[preserved_end..] {
                frame_candidates.push((statement, true));
                let mut nested = Vec::new();
                collect_nested_async_statements(statement, &mut nested);
                frame_candidates.extend(nested.into_iter().map(|statement| (statement, true)));
            }
            for (stmt, after_last_suspension) in frame_candidates {
                if let StmtKind::VarDecl {
                    mutable,
                    name,
                    ty,
                    value,
                    ..
                } = stmt.kind()
                {
                    let resolved = self.resolve_binding_type(ty, value.as_ref())?;
                    if after_last_suspension && resolved.is_copy() {
                        continue;
                    }
                    let static_string = !*mutable
                        && matches!(resolved, Type::Str)
                        && value
                            .as_ref()
                            .is_some_and(|value| matches!(value.kind(), ExprKind::StrLit(_)));
                    // `Sender<T>`/`Receiver<T>`/`Mutex<T>`/`MutexGuard<T>`
                    // deliberately do not join this bypass — see the doc
                    // comment on `async_promise_handle` in `type_checker.rs`
                    // for why only `Promise`/`JoinHandle` belong here. They
                    // still need a working *frame slot* though (unlike the
                    // ownership-cleanup skip `promise_handle` governs
                    // elsewhere), so `channel_endpoint` below covers that
                    // narrower need on its own.
                    let promise_handle = matches!(
                        transparent_codegen_type(&resolved),
                        Type::Apply { name, args }
                            if matches!(name.as_str(), "Promise" | "JoinHandle") && args.len() == 1
                    );
                    // One pointer, whether it is written `HttpServer` or
                    // `HttpServer?`: the frame stores the pointer and absence
                    // is the null one.
                    let channel_endpoint = tyrus_core::native_handles::is_handle_type(
                        transparent_codegen_type(&resolved),
                    );
                    // A borrow owns nothing, so the frame stores its bytes and
                    // releases none of them. This arm comes first for that
                    // reason: `transparent_codegen_type` looks straight through
                    // the `&`, so without it a `&string` initialized from an
                    // owned call would be classified `OwnedString` and the frame
                    // would free a buffer belonging to the value it borrowed.
                    //
                    // Keeping the bytes in the frame at all is only sound
                    // because the borrow checker refuses to let a
                    // reference-typed local be live at an `await`
                    // (`validate_no_borrow_across_await`, `borrow_checker.rs`):
                    // the slot is written and read inside a single poll, never
                    // carried across a suspension the referent might not
                    // survive.
                    let borrowed_local = matches!(resolved, Type::Ref(_) | Type::MutRef(_));
                    let local_storage = if borrowed_local {
                        AsyncLocalStorage::None
                    } else if channel_endpoint
                        || value.as_ref().is_some_and(|value| {
                            first_await_expression(value).is_some()
                                && self.async_owned_value_supported(&resolved)
                        })
                    {
                        AsyncLocalStorage::OwnedValue
                    } else if matches!(transparent_codegen_type(&resolved), Type::Str) {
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
                    } else if *mutable
                        && value.as_ref().is_some_and(|value| {
                            self.async_copy_object_expression(&resolved, value)
                        })
                    {
                        AsyncLocalStorage::None
                    } else if ((!*mutable
                        || async_frame_ownable_shape(transparent_codegen_type(&resolved)))
                        && value.as_ref().is_some_and(|value| {
                            self.async_owned_local_expression(&resolved, value)
                        }))
                        || (async_frame_ownable_shape(transparent_codegen_type(&resolved))
                            && self.async_owned_value_supported(&resolved))
                    {
                        AsyncLocalStorage::OwnedValue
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
                    let supported_object = matches!(
                        local_storage,
                        AsyncLocalStorage::StaticObject | AsyncLocalStorage::OwnedValue
                    ) || *mutable
                        && value.as_ref().is_some_and(|value| {
                            self.async_copy_object_expression(&resolved, value)
                        });
                    if !resolved.is_copy()
                        && !borrowed_local
                        && !promise_handle
                        && !channel_endpoint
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
                    if let Some((_, existing, _)) = frame_locals
                        .iter()
                        .find(|(local_name, _, _)| local_name == name)
                    {
                        if existing != &resolved {
                            return Err(format!(
                                "error: async frame locals named `{name}` have incompatible shadowed types `{existing}` and `{resolved}`"
                            ));
                        }
                    } else {
                        frame_locals.push((name.clone(), resolved, local_storage));
                    }
                }
                if let StmtKind::ArrayDestructure {
                    bindings, value, ..
                } = stmt.kind()
                {
                    // `let [tx, rx] = channel<T>();` needs the same real frame
                    // slot a plain `VarDecl` gets above — otherwise the plain
                    // stack `alloca` this destructure emits (`statements.rs`)
                    // does not dominate a later use reached across a suspend
                    // point, an LLVM verifier error. Only `Sender`/`Receiver`
                    // (and any `Copy` element) are supported for now, matching
                    // the scope of Fase 5.
                    if let Some(Type::Tuple(elements)) = self
                        .expr_type_hint(value)
                        .map(|ty| self.resolve_type(&ty))
                        .map(|ty| transparent_codegen_type(&ty).clone())
                    {
                        for (binding, element_ty) in bindings.iter().zip(elements.iter()) {
                            let resolved = self.resolve_type(element_ty);
                            let channel_endpoint = matches!(
                                transparent_codegen_type(&resolved),
                                Type::Apply { name, args }
                                    if matches!(name.as_str(), "Sender" | "Receiver") && args.len() == 1
                            );
                            if !resolved.is_copy() && !channel_endpoint {
                                return Err(format!(
                                    "error: async frame storage for tuple-destructured local `{}` of type `{resolved}` is not implemented yet",
                                    binding.name
                                ));
                            }
                            if !frame_locals
                                .iter()
                                .any(|(local_name, _, _)| local_name == &binding.name)
                            {
                                // `Sender`/`Receiver` own a refcounted runtime
                                // handle that must be released exactly once
                                // when the async task's frame is torn down —
                                // unlike `Promise`/`JoinHandle`'s consumed-
                                // once bypass, so this needs the same
                                // `OwnedValue` storage (and its "initialized"
                                // tracking bit) a plain owned `VarDecl` local
                                // gets, not `None`.
                                let storage = if channel_endpoint {
                                    AsyncLocalStorage::OwnedValue
                                } else {
                                    AsyncLocalStorage::None
                                };
                                frame_locals.push((binding.name.clone(), resolved, storage));
                            }
                        }
                    }
                }
                if let StmtKind::For { init, .. } = stmt.kind() {
                    if let StmtKind::VarDecl {
                        name, ty, value, ..
                    } = init.kind()
                    {
                        let resolved = self.resolve_binding_type(ty, value.as_ref())?;
                        if !resolved.is_copy() {
                            return Err(format!(
                                "error: async for initializer `{name}` of type `{resolved}` requires owned frame storage"
                            ));
                        }
                        if !frame_locals
                            .iter()
                            .any(|(local_name, _, _)| local_name == name)
                        {
                            frame_locals.push((name.clone(), resolved, AsyncLocalStorage::None));
                        }
                    }
                }
                if let StmtKind::ForOf { name, iterable, .. } = stmt.kind() {
                    let element_type = self
                        .expr_type_hint(iterable)
                        .or_else(|| {
                            let ExprKind::Ident(iterable_name) = iterable.kind() else {
                                return None;
                            };
                            frame_locals
                                .iter()
                                .find(|(local_name, _, _)| local_name == iterable_name)
                                .map(|(_, ty, _)| ty.clone())
                        })
                        .and_then(|ty| match transparent_codegen_type(&ty) {
                            Type::Array(element) if element.is_copy() => {
                                Some(self.resolve_type(element))
                            }
                            _ => None,
                        })
                        .ok_or_else(|| {
                            format!(
                                "error: async for...of binding `{name}` requires a Copy array element"
                            )
                        })?;
                    if !frame_locals
                        .iter()
                        .any(|(local_name, _, _)| local_name == name)
                    {
                        frame_locals.push((name.clone(), element_type, AsyncLocalStorage::None));
                    }
                }
            }
        }
        for site in &await_sites {
            if let AsyncAwaitKind::FinallyCompletion {
                mode_storage,
                throw_storage,
                return_storage,
                first_in_finally: true,
                ..
            } = &site.kind
            {
                frame_locals.push((mode_storage.clone(), Type::I32, AsyncLocalStorage::None));
                frame_locals.push((throw_storage.clone(), Type::Str, AsyncLocalStorage::None));
                if let Some(return_storage) = return_storage {
                    frame_locals.push((
                        return_storage.clone(),
                        payload_type.clone(),
                        if payload_type.is_copy() {
                            AsyncLocalStorage::None
                        } else {
                            AsyncLocalStorage::OwnedValue
                        },
                    ));
                }
            }
            if let AsyncAwaitKind::SwitchCaseExpression {
                subject_storage,
                subject_type,
                ..
            } = &site.kind
            {
                let resolved = self.resolve_type(subject_type);
                if !resolved.is_copy() && !self.async_owned_value_supported(&resolved) {
                    return Err(format!(
                        "error: async switch subject of type `{resolved}` cannot be preserved across a suspending case expression"
                    ));
                }
                if !frame_locals
                    .iter()
                    .any(|(name, _, _)| name == subject_storage)
                {
                    frame_locals.push((
                        subject_storage.clone(),
                        resolved.clone(),
                        if resolved.is_copy() {
                            AsyncLocalStorage::None
                        } else {
                            AsyncLocalStorage::OwnedValue
                        },
                    ));
                }
            }
        }
        for group in &catch_await_groups {
            frame_locals.push((
                group.storage_name.clone(),
                self.resolve_type(&group.catch_type),
                AsyncLocalStorage::OwnedValue,
            ));
        }
        for group in &finally_await_groups {
            frame_locals.push((
                group.mode_storage.clone(),
                Type::I32,
                AsyncLocalStorage::None,
            ));
            frame_locals.push((
                group.failure_storage.clone(),
                Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                },
                AsyncLocalStorage::None,
            ));
            if let Some(completion) = &group.completion {
                frame_locals.push((
                    completion.mode_storage.clone(),
                    Type::I32,
                    AsyncLocalStorage::None,
                ));
                frame_locals.push((
                    completion.throw_storage.clone(),
                    Type::Str,
                    AsyncLocalStorage::OwnedValue,
                ));
                if !matches!(transparent_codegen_type(&payload_type), Type::Void) {
                    frame_locals.push((
                        completion.return_storage.clone(),
                        payload_type.clone(),
                        if payload_type.is_copy() {
                            AsyncLocalStorage::None
                        } else {
                            AsyncLocalStorage::OwnedValue
                        },
                    ));
                }
            }
        }
        let mut expression_temporaries = Vec::new();
        for site in &await_sites {
            let (span, ty, prefixes) = match &site.kind {
                AsyncAwaitKind::Expression {
                    span, ty, prefixes, ..
                } => (span, ty, prefixes),
                AsyncAwaitKind::SwitchCaseExpression {
                    span,
                    payload_type,
                    prefixes,
                    ..
                } => (span, payload_type, prefixes),
                _ => continue,
            };
            for (expression, prefix_type) in prefixes {
                if !expression_temporaries
                    .iter()
                    .any(|(existing, _)| existing == &expression.span)
                {
                    expression_temporaries.push((expression.span, prefix_type.clone()));
                }
            }
            if !expression_temporaries
                .iter()
                .any(|(existing, _)| existing == span)
            {
                expression_temporaries.push((*span, ty.clone()));
            }
        }
        let mut for_of_awaits = Vec::new();
        for site in &await_sites {
            if let Some(contexts) = control_flow_contexts(site) {
                for (depth, _) in contexts
                    .iter()
                    .enumerate()
                    .filter(|(_, context)| matches!(context, AsyncControlContext::ForOf { .. }))
                {
                    let key = AsyncForOfSlotKey::RecursiveControl(site.outer_index, depth);
                    if !for_of_awaits.contains(&key) {
                        for_of_awaits.push(key);
                    }
                }
                continue;
            }
            let key = match &site.kind {
                AsyncAwaitKind::ForOfBody { .. } => {
                    Some(AsyncForOfSlotKey::Statement(site.outer_index))
                }
                AsyncAwaitKind::IfBranch {
                    control_context: Some(AsyncControlContext::ForOf { .. }),
                    ..
                } => Some(AsyncForOfSlotKey::Statement(site.outer_index)),
                AsyncAwaitKind::SwitchSubject { context, .. }
                | AsyncAwaitKind::SwitchCaseExpression { context, .. }
                | AsyncAwaitKind::Switch { context, .. } => context
                    .as_ref()
                    .filter(|context| matches!(context, AsyncSwitchContext::ForOf { .. }))
                    .map(|_| AsyncForOfSlotKey::SwitchContext(site.outer_index)),
                _ => None,
            };
            if let Some(key) = key {
                if !for_of_awaits.contains(&key) {
                    for_of_awaits.push(key);
                }
            }
            if let AsyncAwaitKind::Switch {
                await_clause,
                entry_guard: Some(guard),
                ..
            } = &site.kind
            {
                if guard.for_of.is_some() {
                    let key = AsyncForOfSlotKey::SwitchClause(site.outer_index, *await_clause);
                    if !for_of_awaits.contains(&key) {
                        for_of_awaits.push(key);
                    }
                }
            }
        }
        self.async_prescan_types = previous_prescan;
        // A local that owns something needs the teardown a frame provides, even
        // in a function that never actually suspends. Without this clause an
        // `async` function with no `await` got no frame, so no drop glue was
        // emitted and `tyrus_async_task_new` was handed a null one — every
        // owned local it declared leaked, with nothing anywhere to release it.
        // `const [tx, rx] = channel<T>(1);` in an `async main` with no
        // suspension leaked the sender, the receiver and tokio's own buffer;
        // adding a single `await` to the same program freed all three, which is
        // what located this.
        let owns_frame_local = frame_locals
            .iter()
            .any(|(_, _, storage)| !matches!(storage, AsyncLocalStorage::None));
        let frame_type = (!await_sites.is_empty()
            || !catch_await_groups.is_empty()
            || !finally_await_groups.is_empty()
            || !frame_params.is_empty()
            || owns_frame_local)
            .then(|| {
                let mut fields: Vec<BasicTypeEnum<'ctx>> =
                    vec![self.context.i32_type().into(), pointer.into()];
                fields.extend(
                    frame_params
                        .iter()
                        .map(|parameter| self.llvm_type(&parameter.ty)),
                );
                fields.extend(frame_locals.iter().map(|(_, ty, _)| self.llvm_type(ty)));
                fields.extend(
                    expression_temporaries
                        .iter()
                        .map(|(_, ty)| self.llvm_type(ty)),
                );
                for _ in &for_of_awaits {
                    fields.push(pointer.into());
                    fields.push(self.context.i64_type().into());
                    fields.push(self.context.i64_type().into());
                }
                fields.extend(
                    frame_locals
                        .iter()
                        .filter(|(_, _, storage)| {
                            matches!(storage, AsyncLocalStorage::TrackedString)
                        })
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
                fields.extend(
                    frame_locals
                        .iter()
                        .filter(|(_, _, storage)| matches!(storage, AsyncLocalStorage::OwnedValue))
                        .map(|_| BasicTypeEnum::IntType(self.context.bool_type())),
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
            let async_expression_slots = expression_temporaries
                .iter()
                .enumerate()
                .map(|(index, (span, _))| {
                    let slot = self
                        .builder
                        .build_struct_gep(
                            frame_type,
                            frame,
                            (index + frame_params.len() + frame_locals.len() + 2) as u32,
                            "async.frame.await.value",
                        )
                        .unwrap();
                    (*span, slot)
                })
                .collect::<HashMap<_, _>>();
            let for_of_slot_base =
                frame_params.len() + frame_locals.len() + expression_temporaries.len() + 2;
            let async_for_of_slots = for_of_awaits
                .iter()
                .enumerate()
                .map(|(offset, slot_key)| {
                    let field = for_of_slot_base + offset * 3;
                    let data = self
                        .builder
                        .build_struct_gep(frame_type, frame, field as u32, "async.for_of.data")
                        .unwrap();
                    let length = self
                        .builder
                        .build_struct_gep(
                            frame_type,
                            frame,
                            (field + 1) as u32,
                            "async.for_of.length",
                        )
                        .unwrap();
                    let index = self
                        .builder
                        .build_struct_gep(
                            frame_type,
                            frame,
                            (field + 2) as u32,
                            "async.for_of.index",
                        )
                        .unwrap();
                    (*slot_key, (data, length, index))
                })
                .collect::<HashMap<_, _>>();
            let mut string_ownership = HashMap::new();
            let mut ownership_index = frame_params.len()
                + frame_locals.len()
                + expression_temporaries.len()
                + for_of_awaits.len() * 3
                + 2;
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
            let mut owned_initialization = HashMap::new();
            for (local_name, _, storage) in &frame_locals {
                if !matches!(storage, AsyncLocalStorage::OwnedValue) {
                    continue;
                }
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        ownership_index as u32,
                        &format!("async.frame.local.{local_name}.initialized"),
                    )
                    .unwrap();
                owned_initialization.insert(local_name.clone(), slot);
                ownership_index += 1;
            }
            self.async_frame_owned_initialization
                .push(owned_initialization);
            self.async_frame_tracked_copy_arrays.push(
                frame_locals
                    .iter()
                    .filter(|(_, _, storage)| {
                        matches!(storage, AsyncLocalStorage::TrackedCopyArray)
                    })
                    .map(|(name, _, _)| name.clone())
                    .collect(),
            );
            self.async_frame_owned_values.push(
                frame_locals
                    .iter()
                    .filter(|(_, _, storage)| matches!(storage, AsyncLocalStorage::OwnedValue))
                    .map(|(name, _, _)| name.clone())
                    .collect(),
            );
            self.async_frame_local_storage.push(
                frame_locals
                    .iter()
                    .map(|(name, _, storage)| (name.clone(), *storage))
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
            let mut catch_resume_blocks = Vec::new();
            for group in &catch_await_groups {
                for index in 0..group.sites.len() {
                    catch_resume_blocks.push(self.context.append_basic_block(
                        poll,
                        &format!("async.catch.{}.state.{index}", group.outer_index),
                    ));
                }
            }
            let mut finally_resume_blocks = Vec::new();
            for group in &finally_await_groups {
                for index in 0..group.sites.len() {
                    finally_resume_blocks.push(self.context.append_basic_block(
                        poll,
                        &format!("async.finally.{}.state.{index}", group.outer_index),
                    ));
                }
            }
            let dispatch_count =
                await_sites.len() + catch_resume_blocks.len() + finally_resume_blocks.len();
            if dispatch_count == 0 {
                self.builder
                    .build_unconditional_branch(segments[0])
                    .unwrap();
            }
            for next_state in 1..=dispatch_count {
                let matches_state = self
                    .builder
                    .build_int_compare(
                        inkwell::IntPredicate::EQ,
                        state,
                        self.context.i32_type().const_int(next_state as u64, false),
                        &format!("async.is_state.{next_state}"),
                    )
                    .unwrap();
                let destination = if next_state <= await_sites.len() {
                    segments[next_state]
                } else if next_state <= await_sites.len() + catch_resume_blocks.len() {
                    catch_resume_blocks[next_state - await_sites.len() - 1]
                } else {
                    finally_resume_blocks
                        [next_state - await_sites.len() - catch_resume_blocks.len() - 1]
                };
                let fallback = if next_state == dispatch_count {
                    segments[0]
                } else {
                    self.context
                        .append_basic_block(poll, &format!("async.dispatch.{next_state}"))
                };
                self.builder
                    .build_conditional_branch(matches_state, destination, fallback)
                    .unwrap();
                if next_state != dispatch_count {
                    self.builder.position_at_end(fallback);
                }
            }

            let mut blocks = AsyncBlockRegistry::default();
            for (site_index, site) in await_sites.iter().enumerate() {
                let guarded = match &site.kind {
                    AsyncAwaitKind::WhileCondition {
                        condition: Some(condition),
                        ..
                    }
                    | AsyncAwaitKind::DoWhileCondition {
                        condition: Some(condition),
                        ..
                    }
                    | AsyncAwaitKind::ForCondition {
                        condition: Some(condition),
                        ..
                    } => condition.guard.is_some(),
                    _ => false,
                };
                if guarded {
                    blocks.expression_guard_blocks.insert(
                        site_index,
                        self.context
                            .append_basic_block(poll, "async.loop.guard.after"),
                    );
                }
            }
            for (segment_index, segment) in segments.iter().enumerate() {
                self.builder.position_at_end(*segment);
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
                if segment_index > 0
                    && matches!(
                        self.emit_async_resume_segment(
                            segment_index,
                            &await_sites,
                            &catch_await_groups,
                            &finally_await_groups,
                            &catch_resume_blocks,
                            &mut blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_result,
                            &payload_type,
                            &async_expression_slots,
                            &async_for_of_slots,
                        )?,
                        AsyncSegmentFlow::SkipRest
                    )
                {
                    continue;
                }

                self.emit_async_segment_body(
                    segment_index,
                    body,
                    &await_sites,
                    &catch_await_groups,
                    &finally_await_groups,
                    &mut blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    &async_expression_slots,
                    &async_for_of_slots,
                )?;
            }
            if (!catch_await_groups.is_empty() || !finally_await_groups.is_empty())
                && !self.current_block_terminated()
            {
                self.emit_owned_closure_cleanups(None)?;
                if matches!(payload_type, Type::Void) {
                    self.emit_async_void_ready(async_result);
                } else {
                    self.builder.build_unreachable().unwrap();
                }
            }
            self.emit_async_catch_resume(
                &await_sites,
                &catch_await_groups,
                &finally_await_groups,
                &catch_resume_blocks,
                &blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_result,
            )?;
            self.emit_async_finally_resume(
                &await_sites,
                &finally_await_groups,
                &catch_resume_blocks,
                &finally_resume_blocks,
                &blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_result,
            )?;
        } else {
            self.async_frame_slots.push(HashMap::new());
            self.async_frame_string_ownership.push(HashMap::new());
            self.async_frame_tracked_copy_arrays.push(HashSet::new());
            self.async_frame_string_array_ownership.push(HashMap::new());
            self.async_frame_owned_values.push(HashSet::new());
            self.async_frame_owned_initialization.push(HashMap::new());
            self.async_frame_local_storage.push(HashMap::new());
            for stmt in body {
                self.emit_stmt(stmt, poll)?;
            }
        }
        if !self.current_block_terminated() {
            self.emit_owned_closure_cleanups(None)?;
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
        self.async_frame_owned_values.pop();
        self.async_frame_owned_initialization.pop();
        self.async_frame_local_storage.pop();
        self.async_results.pop();
        self.async_await_values.pop();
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
        let pending = self.declare_libc_fn("tyrus_promise_pending", &[], Some(pointer.into()));
        let promise = self
            .builder
            .build_call(pending, &[], "async.main.promise")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let task_new = self.declare_libc_fn(
            "tyrus_async_task_new",
            &[
                pointer.into(),
                pointer.into(),
                pointer.into(),
                pointer.into(),
            ],
            Some(pointer.into()),
        );
        let frame = if let Some(frame_type) = frame_type {
            let (calloc, nmemb, size) = self.declare_calloc(
                self.context.i64_type().const_int(1, false),
                frame_type.size_of().unwrap(),
            );
            let frame = self
                .builder
                .build_call(calloc, &[nmemb.into(), size.into()], "async.frame")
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
                self.store_async_frame_parameter(
                    function,
                    parameter,
                    slot,
                    value,
                    index < self.async_capture_param_count,
                )?;
            }
            frame
        } else {
            pointer.const_null()
        };
        let drop_frame = if let Some(frame_type) = frame_type {
            let wrapper_block = self.builder.get_insert_block().unwrap();
            let drop = self.emit_async_frame_drop(
                name,
                frame_type,
                &frame_params,
                &frame_locals,
                &expression_temporaries,
                for_of_awaits.len() * 3,
            );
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
        let schedule = self.declare_libc_fn("tyrus_async_task_schedule", &[pointer.into()], None);
        self.builder
            .build_call(schedule, &[task.into()], "")
            .unwrap();
        let block_on = self.declare_libc_fn(
            "tyrus_async_block_on",
            &[pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let task_free = self.declare_libc_fn("tyrus_async_task_free", &[pointer.into()], None);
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
            let promise_free = self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
            self.builder
                .build_call(promise_free, &[promise.into()], "")
                .unwrap();
            self.emit_runtime_shutdown();
            self.builder.build_return(Some(&status)).unwrap();
        } else {
            self.builder.build_return(Some(&promise)).unwrap();
        }
        Ok(())
    }

    fn store_async_frame_parameter(
        &mut self,
        _function: FunctionValue<'ctx>,
        parameter: &AsyncFrameParam,
        slot: PointerValue<'ctx>,
        mut value: BasicValueEnum<'ctx>,
        is_capture: bool,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        if async_promise_handle(&parameter.ty) {
            let retain = self.declare_libc_fn(
                "tyrus_promise_retain",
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
            value = self
                .emit_string_clone(value.into_struct_value(), "async.frame.param.string.clone")?;
        } else if let Type::Array(element) = transparent_codegen_type(&parameter.ty) {
            let string_elements = matches!(transparent_codegen_type(element), Type::Str);
            // A rest parameter of Copy elements used to be adopted by pointer
            // here — stored without cloning — while every other array
            // parameter below clones. That made two owners of one buffer: the
            // caller synthesizes the rest array as a temporary and releases it
            // right after the call (`async_argument_cleanups`), and the frame's
            // drop glue released it again. Worse than the double free, an async
            // callee's frame outlives the call, so reading `values[i]` after
            // the caller's release was a use-after-free. Cloning like every
            // sibling case gives the frame a buffer of its own.
            if !element.is_copy() && !string_elements {
                self.emit_async_clone_value_into(slot, value, &parameter.ty)?;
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
                    "tyrus_array_clone_strings",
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
                    "tyrus_array_slice",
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
            return Ok(());
        } else if is_capture && async_ref_counted_native_handle(&parameter.ty) {
            self.emit_async_clone_value_into(slot, value, &parameter.ty)?;
            return Ok(());
        } else if matches!(transparent_codegen_type(&parameter.ty), Type::Optional(_))
            || self.async_object_fields(&parameter.ty).is_some()
        {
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

    /// `Type::is_copy()` has no case for `Type::Named` at all — it cannot see
    /// past the name to know whether it is a `ResolvedEnum` (a plain integer
    /// repr, genuinely `Copy`, e.g. `DirEntryType`) or a heap-owning
    /// interface/class, since that distinction lives in the codegen's own
    /// `self.enums` registry, not in the AST-level `Type`. Every `is_copy()`
    /// check below that decides whether a value needs drop glue must go
    /// through this instead: undercounting a `ResolvedEnum` field as "not
    /// Copy" does not just skip an optimization, it makes `async_frame_object`
    /// answer "not supported" for the whole enclosing struct (its `.all(...)`
    /// over fields), so a struct with an enum field never gets the owned-drop
    /// path — and the fallback in `emit_owned_native_value_free` is a no-op
    /// for named non-interface types, so no field, array buffer, or nested
    /// allocation is ever freed. `DirEntry { name: string, type: DirEntryType
    /// }` hit exactly this: `type` sank the whole struct's "supported" check,
    /// and `readdir`'s `Array<DirEntry>` leaked both the array buffer and
    /// every entry's `name` on every call.
    fn is_copy_for_async(&self, ty: &Type) -> bool {
        ty.is_copy()
            || matches!(transparent_codegen_type(ty), Type::Named(name) if self.enums.contains_key(name))
    }

    fn async_frame_object(&self, ty: &Type) -> bool {
        self.async_object_fields(ty).is_some_and(|fields| {
            fields.iter().all(|field| {
                let field_type = self.resolve_type(&field_storage_type(field));
                self.is_copy_for_async(&field_type) || self.async_owned_value_supported(&field_type)
            })
        })
    }

    pub(super) fn async_owned_value_supported(&self, ty: &Type) -> bool {
        let ty = self.resolve_type(ty);
        match transparent_codegen_type(&ty) {
            Type::Named(name) if name == "DigestStream" => false,
            Type::Named(name) if name == "TcpStream" => true,
            Type::Named(name) if matches!(name.as_str(), "TcpListener" | "UdpSocket") => true,
            Type::Named(name) if name == "Error" => true,
            // `Semaphore`/`SemaphorePermit` carry no type parameter, unlike
            // `Mutex<T>`/`RwLock<T>` below, so they are `Type::Named` — same
            // "needs real scope-exit cleanup" rationale otherwise.
            Type::Named(name) if matches!(name.as_str(), "Semaphore" | "SemaphorePermit") => true,
            // Unlike `Promise`/`JoinHandle` (see `async_promise_handle`'s doc
            // comment in `type_checker.rs`), a channel endpoint has no single
            // consuming operation, so it needs the same real scope-exit
            // cleanup any other owned native handle gets. `Mutex`/`MutexGuard`
            // share the same need: a `Mutex<T>` handle moved into a task and
            // a `MutexGuard<T>` local both need to release something (a
            // reference, a held lock) exactly once at scope exit. `RwLock`/
            // `RwReadGuard`/`RwWriteGuard` mirror `Mutex`/`MutexGuard` exactly.
            Type::Apply { name, args }
                if matches!(
                    name.as_str(),
                    "Sender"
                        | "Receiver"
                        | "Mutex"
                        | "MutexGuard"
                        | "RwLock"
                        | "RwReadGuard"
                        | "RwWriteGuard"
                        | "ReadableStream"
                        | "WritableStream"
                ) =>
            {
                args.len() == 1
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "DuplexStream" | "TransformStream") =>
            {
                args.len() == 2
            }
            Type::Lit(_) => true,
            Type::Str => true,
            Type::Array(element) => {
                self.is_copy_for_async(element) || self.async_owned_value_supported(element)
            }
            Type::Optional(inner) => {
                self.is_copy_for_async(inner) || self.async_owned_value_supported(inner)
            }
            Type::Result { success, error } => {
                (self.is_copy_for_async(success) || self.async_owned_value_supported(success))
                    && (self.is_copy_for_async(error) || self.async_owned_value_supported(error))
            }
            // A union of literal types is its tag and nothing else: one byte,
            // no buffer, nothing to clone and nothing to drop. Saying it is an
            // *owned* value made every call returning one register a cleanup,
            // and a call inside a ternary branch then had its cleanup emitted
            // after the merge — `Instruction does not dominate all uses`.
            // `Type::is_copy` agrees, so an async frame still stores one, by
            // copy, which is what a byte wants.
            Type::Union(variants) if Self::union_is_payload_free(variants) => false,
            Type::Union(variants) => variants.iter().all(|variant| {
                self.is_copy_for_async(variant) || self.async_owned_value_supported(variant)
            }),
            Type::Tuple(elements) => elements.iter().all(|element| {
                self.is_copy_for_async(element) || self.async_owned_value_supported(element)
            }),
            Type::Named(_) | Type::Object(_) => self.async_frame_object(&ty),
            _ => false,
        }
    }

    fn async_owned_local_expression(&self, ty: &Type, expression: &Expr) -> bool {
        if matches!(transparent_codegen_type(ty), Type::Named(name) if name == "DigestStream")
            && matches!(expression.kind(), ExprKind::MethodCall { .. })
        {
            return true;
        }
        if !self.async_owned_value_supported(ty) {
            return false;
        }
        match (transparent_codegen_type(ty), expression.kind()) {
            (_, ExprKind::FnCall { .. }) if self.owned_user_function_call(expression) => true,
            (Type::Array(element), ExprKind::ArrayLit(values)) if !element.is_copy() => values
                .iter()
                .all(|value| !matches!(value.kind(), ExprKind::Spread(_))),
            (Type::Array(_), ExprKind::ArrayRepeat { .. }) => true,
            (Type::Optional(_), _) => true,
            (Type::Named(_) | Type::Object(_), ExprKind::ObjectLit(_)) => true,
            _ => false,
        }
    }

    fn async_payload_supported(&self, ty: &Type) -> bool {
        let ty = self.resolve_type(ty);
        if matches!(transparent_codegen_type(&ty), Type::Void | Type::Str) || ty.is_copy() {
            return true;
        }
        match transparent_codegen_type(&ty) {
            Type::Array(_)
            | Type::Optional(_)
            | Type::Result { .. }
            | Type::Union(_)
            | Type::Named(_)
            | Type::Object(_) => self.async_owned_value_supported(&ty),
            _ => false,
        }
    }

    fn emit_async_frame_drop(
        &mut self,
        name: &str,
        frame_type: inkwell::types::StructType<'ctx>,
        frame_params: &[AsyncFrameParam],
        frame_locals: &[(String, Type, AsyncLocalStorage)],
        expression_temporaries: &[(Span, Type)],
        for_of_field_count: usize,
    ) -> FunctionValue<'ctx> {
        let continuation_field_count = expression_temporaries.len() + for_of_field_count;
        // Read before any nested emission can change it: the leading parameters
        // of a closure's async function are its captures, and the environment
        // owns those.
        let capture_param_count = self.async_capture_param_count;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let drop = self.module.add_function(
            &format!("__tyrus_async_drop_{name}"),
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
        let promise_free = self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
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
        for (index, (_, ty)) in expression_temporaries.iter().enumerate() {
            if ty.is_copy() {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + frame_locals.len() + 2) as u32,
                    "async.drop.expression.temporary",
                )
                .unwrap();
            self.emit_async_drop_value_in_place(drop, slot, ty)
                .expect("async expression temporary drop glue must be supported");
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
                .build_load(
                    self.string_abi_type(),
                    slot,
                    &format!("async.drop.{field_name}"),
                )
                .unwrap()
                .into_struct_value();
            self.emit_string_release(value)
                .expect("releasing a captured string is always emittable");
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
                .build_load(
                    self.string_abi_type(),
                    slot,
                    &format!("async.drop.{local_name}"),
                )
                .unwrap()
                .into_struct_value();
            self.emit_string_release(value)
                .expect("releasing an async frame local is always emittable");
        }
        let mut ownership_index =
            frame_params.len() + frame_locals.len() + continuation_field_count + 2;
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
            // The tracked bit says whether this frame owns the string; the
            // value says how to give it up, which is no longer "free the
            // pointer" now that the allocation starts before the text.
            let value = self
                .builder
                .build_load(
                    self.string_abi_type(),
                    slot,
                    &format!("async.drop.{local_name}"),
                )
                .unwrap()
                .into_struct_value();
            self.emit_string_release(value)
                .expect("releasing a tracked frame local is always emittable");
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
            self.declare_libc_fn("tyrus_array_drop_string_contents", &[pointer.into()], None);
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
        for (index, (local_name, local_type, storage)) in frame_locals.iter().enumerate() {
            if !matches!(storage, AsyncLocalStorage::OwnedValue) {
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
            let initialized_slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    ownership_index as u32,
                    &format!("async.drop.{local_name}.initialized.slot"),
                )
                .unwrap();
            ownership_index += 1;
            let initialized = self
                .builder
                .build_load(
                    self.context.bool_type(),
                    initialized_slot,
                    &format!("async.drop.{local_name}.initialized"),
                )
                .unwrap()
                .into_int_value();
            let release = self
                .context
                .append_basic_block(drop, "release.initialized.owned.local");
            let next = self
                .context
                .append_basic_block(drop, "next.initialized.owned.local");
            self.builder
                .build_conditional_branch(initialized, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            self.emit_async_drop_value_in_place(drop, slot, local_type)
                .unwrap();
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(next).unwrap();
            }
            self.builder.position_at_end(next);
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
            self.declare_libc_fn("tyrus_array_drop_string_contents", &[pointer.into()], None);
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
            let generic_owned = matches!(
                transparent_codegen_type(&parameter.ty),
                Type::Array(element) if !element.is_copy() && !matches!(transparent_codegen_type(element), Type::Str)
            ) || matches!(
                transparent_codegen_type(&parameter.ty),
                Type::Optional(inner) if !inner.is_copy()
            ) || matches!(
                transparent_codegen_type(&parameter.ty),
                Type::Apply { name, args }
                    if matches!(
                        name.as_str(),
                        "Sender"
                            | "Receiver"
                            | "Mutex"
                            | "MutexGuard"
                            | "RwLock"
                            | "RwReadGuard"
                            | "RwWriteGuard"
                    ) && args.len() == 1
            ) || matches!(
                transparent_codegen_type(&parameter.ty),
                Type::Named(name) if matches!(name.as_str(), "Semaphore" | "SemaphorePermit")
            ) || self.async_object_fields(&parameter.ty).is_some();
            if !generic_owned {
                continue;
            }
            // A capture is borrowed, not owned: the closure's environment drop
            // releases it. Releasing it here as well frees a reference nobody
            // took — measured as a double free of `Arc<TyrusMutex>` that valgrind
            // caught in `__tyrus_async_drop_*` and that showed up as heap
            // corruption far from here.
            if parameter_index < capture_param_count
                && !async_ref_counted_native_handle(&parameter.ty)
            {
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
            "tyrus_promise_fulfill",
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
        source: &Expr,
    ) {
        self.emit_async_value_ready_with_ownership(result, value, value_type, Some(source));
    }

    pub(super) fn emit_async_transferred_value_ready(
        &mut self,
        result: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        value_type: &Type,
    ) {
        self.emit_async_value_ready_with_ownership(result, value, value_type, None);
    }

    /// Fulfils a `Promise<T?>` with an empty optional. A bare `return;` in such a
    /// function means "no value", which is an optional holding null — not a void
    /// payload. Fulfilling with a null payload box instead would leave the awaiting
    /// side dereferencing null when it reads the value out of the box.
    pub(super) fn emit_async_empty_optional_ready(
        &mut self,
        result: PointerValue<'ctx>,
        payload_type: &Type,
    ) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        self.emit_async_value_ready_with_ownership(
            result,
            pointer.const_null().into(),
            payload_type,
            None,
        );
    }

    fn emit_async_error_binding(
        &mut self,
        dependency: PointerValue<'ctx>,
        binding: &str,
        binding_type: &Type,
        destination: Option<PointerValue<'ctx>>,
    ) -> Result<AsyncErrorCleanup<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let resolved = self.resolve_type(binding_type);
        if matches!(&resolved, Type::Named(name) if name == "AggregateError") {
            let clone = self.declare_libc_fn(
                "tyrus_promise_clone_aggregate_error",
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
            let slot = destination.unwrap_or_else(|| {
                self.builder
                    .build_alloca(self.llvm_type(&resolved), binding)
                    .unwrap()
            });
            self.builder.build_store(slot, value).unwrap();
            if destination.is_some() {
                self.mark_async_frame_slot_initialized(slot, true);
            }
            self.store_var(binding, slot, resolved);
            return Ok(AsyncErrorCleanup::Aggregate(aggregate));
        }
        let error_message = self.declare_libc_fn(
            "tyrus_promise_error_message",
            &[pointer.into()],
            Some(self.string_abi_type()),
        );
        let message = self
            .builder
            .build_call(error_message, &[dependency.into()], "async.error.message")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value();
        let owned_message = self.emit_string_clone(message, "async.error.message.clone")?;
        // Whether this binding is a structured `code`/`message` error is
        // decided by the shape the interface actually declares, not by its
        // name. Materializing on a naming convention was tried and reverted:
        // it accepted any `<Module>Error`, including one whose fields were not
        // two strings, and filled it with whatever happened to be there. The
        // layout is the only thing that says this code can fill it correctly.
        let structured = self.is_structured_error_binding(&resolved);
        let net_code = if structured {
            let error_code = self.declare_libc_fn(
                "tyrus_promise_error_code",
                &[pointer.into()],
                Some(self.string_abi_type()),
            );
            let code = self
                .builder
                .build_call(error_code, &[dependency.into()], "async.error.code")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_struct_value();
            // Lent by the runtime, like the message: cloned here because the
            // frame outlives the promise it came from.
            Some(
                self.emit_string_clone(code, "async.error.code.clone")?
                    .into_struct_value(),
            )
        } else {
            None
        };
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
            Type::Str => owned_message,
            Type::Named(_) if structured => {
                let code =
                    net_code.ok_or_else(|| "error: missing structured error code".to_string())?;
                let error_type = self.llvm_type(&resolved).into_struct_type();
                let error = self
                    .builder
                    .build_insert_value(error_type.const_zero(), code, 0, "async.error.code")
                    .map_err(|error| error.to_string())?;
                self.builder
                    .build_insert_value(error, owned_message, 1, "async.error.message")
                    .map_err(|error| error.to_string())?
                    .into_struct_value()
                    .into()
            }
            _ => {
                return Err(format!(
                    "error: async catch binding `{binding}` must use `Error` until aggregate materialization is available"
                ));
            }
        };
        let slot = destination.unwrap_or_else(|| {
            self.builder
                .build_alloca(self.llvm_type(&resolved), binding)
                .unwrap()
        });
        self.builder.build_store(slot, value).unwrap();
        if destination.is_some() {
            self.mark_async_frame_slot_initialized(slot, true);
        }
        self.store_var(binding, slot, resolved);
        let owned_message = owned_message.into_struct_value();
        Ok(match net_code {
            Some(code) => AsyncErrorCleanup::NetError {
                code,
                message: owned_message,
            },
            None => AsyncErrorCleanup::Message(owned_message),
        })
    }

    /// Whether an async `catch` binding is a structured error this code can
    /// fill: exactly a `code` string followed by a `message` string.
    ///
    /// The rejected promise carries those two and nothing else, so a type with
    /// any other shape cannot be materialized from it. Refusing at compile time
    /// is the point: the alternative that was tried filled whatever fields
    /// existed and produced a caught error holding garbage, which is worse than
    /// not compiling.
    fn is_structured_error_binding(&self, ty: &Type) -> bool {
        let Type::Named(name) = ty else {
            return false;
        };
        let Some(fields) = self.interfaces.get(name) else {
            return false;
        };
        fields.len() == 2
            && fields[0].name == "code"
            && matches!(fields[0].ty, Type::Str)
            && fields[1].name == "message"
            && matches!(fields[1].ty, Type::Str)
    }

    fn emit_async_error_cleanup(&mut self, cleanup: &AsyncErrorCleanup<'ctx>) {
        match cleanup {
            // A string value is released the way every string is: through the
            // ownership bit it carries.
            AsyncErrorCleanup::Message(message) => {
                self.emit_string_release(*message)
                    .expect("releasing a caught message is always emittable");
            }
            AsyncErrorCleanup::NetError { code, message } => {
                self.emit_string_release(*code)
                    .expect("releasing a caught error code is always emittable");
                self.emit_string_release(*message)
                    .expect("releasing a caught message is always emittable");
            }
            AsyncErrorCleanup::Aggregate(aggregate) => {
                let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                let drop = self.declare_libc_fn(
                    "tyrus_drop_async_aggregate_error",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(drop, &[(*aggregate).into()], "")
                    .unwrap();
            }
        }
    }

    pub(super) fn emit_active_async_catch_cleanup(
        &mut self,
        poll: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let Some(scope) = self.async_catch_cleanup_scopes.last().cloned() else {
            return Ok(());
        };
        self.clear_async_frame_local_before_store(
            poll,
            &scope.storage_name,
            scope.slot,
            &scope.ty,
        )?;
        self.builder
            .build_store(scope.slot, self.llvm_type(&scope.ty).const_zero())
            .unwrap();
        Ok(())
    }

    pub(super) fn transfer_active_async_catch_binding(&mut self, expr: &Expr) {
        let ExprKind::Ident(name) = expr.kind() else {
            return;
        };
        let slot = {
            let Some(scope) = self.async_catch_cleanup_scopes.last_mut() else {
                return;
            };
            if scope.binding != *name || scope.transferred {
                return;
            }
            scope.transferred = true;
            scope.slot
        };
        self.mark_async_frame_slot_uninitialized(slot);
    }

    fn emit_async_value_ready_with_ownership(
        &mut self,
        result: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        value_type: &Type,
        source: Option<&Expr>,
    ) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let payload = self
            .heap_alloc(self.llvm_type(value_type), "async.payload")
            .unwrap();
        if let Some(source) = source {
            self.emit_async_clone_value_into(payload, value, value_type)
                .unwrap();
            self.emit_async_cleanup_source_expression(value, value_type, source)
                .unwrap();
        } else {
            self.builder.build_store(payload, value).unwrap();
        }
        let drop_symbol = match transparent_codegen_type(value_type) {
            Type::Str => "tyrus_drop_async_string",
            Type::Array(element) if element.is_copy() => "tyrus_drop_async_copy_array",
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                "tyrus_drop_async_string_array"
            }
            Type::Array(_) | Type::Optional(_) | Type::Named(_) | Type::Object(_) => {
                let drop_payload = self.emit_async_object_payload_drop(value_type).unwrap();
                // `_owned`, not the plain `tyrus_promise_fulfill`: a task
                // cancelled at the exact moment it settles (`race`/`timeout`
                // cancelling the loser right as it finishes, confirmed with
                // valgrind) makes `fulfill` a no-op — the promise is no
                // longer `Pending` — and the box built just above it would
                // otherwise never be freed. `_owned` frees it itself whenever
                // the transition does not go through.
                let fulfill = self.declare_libc_fn(
                    "tyrus_promise_fulfill_owned",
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
            _ => "tyrus_drop_async_box",
        };
        let drop_payload = self.declare_libc_fn(drop_symbol, &[pointer.into()], None);
        let fulfill = self.declare_libc_fn(
            "tyrus_promise_fulfill_owned",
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

    pub(super) fn emit_async_clone_value_into(
        &mut self,
        destination: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let ty = self.resolve_type(ty);
        // `Result<T, E>` has exactly the same runtime representation and
        // ownership rules as the equivalent two-variant union. Keep the
        // public type intact for LLVM layout queries, but dispatch cloning
        // through the union walker so an owned payload receives its own
        // reference instead of being shallow-copied into the destination.
        let result_union = match transparent_codegen_type(&ty) {
            Type::Result { success, error } => Some(Type::Union(vec![
                success.as_ref().clone(),
                error.as_ref().clone(),
            ])),
            _ => None,
        };
        let clone_ty = result_union.as_ref().unwrap_or(&ty);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match transparent_codegen_type(clone_ty) {
            Type::Named(name) if name == "DigestStream" => {
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Named(name) if name == "TcpStream" => {
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Named(name) if name == "TcpListener" => {
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Named(name) if name == "UdpSocket" => {
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Apply { name, args } if name == "Sender" && args.len() == 1 => {
                // Unlike the plain-store handles above, `Sender`/`Receiver`
                // are `Arc`-refcounted (`tyrus_channel_sender_retain` exists
                // for exactly this): retaining here — rather than aliasing
                // the same reference the source binding still owns — is what
                // lets the source and this clone each be freed independently
                // at their own scope exit instead of double-freeing the one
                // reference they'd otherwise share.
                let retain = self.declare_libc_fn(
                    "tyrus_channel_sender_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.sender.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args } if name == "Receiver" && args.len() == 1 => {
                let retain = self.declare_libc_fn(
                    "tyrus_channel_receiver_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.receiver.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "ReadableStream" | "WritableStream")
                    && args.len() == 1 =>
            {
                let (symbol, label) = if name == "ReadableStream" {
                    ("tyrus_readable_stream_retain", "readable")
                } else {
                    ("tyrus_writable_stream_retain", "writable")
                };
                let retain = self.declare_libc_fn(symbol, &[pointer.into()], Some(pointer.into()));
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        &format!("async.stream.{label}.retain"),
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                    && args.len() == 2 =>
            {
                let (symbol, label) = if name == "DuplexStream" {
                    ("tyrus_duplex_stream_retain", "duplex")
                } else {
                    ("tyrus_transform_stream_retain", "transform")
                };
                let retain = self.declare_libc_fn(symbol, &[pointer.into()], Some(pointer.into()));
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        &format!("async.stream.{label}.retain"),
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args } if name == "Mutex" && args.len() == 1 => {
                // `Mutex<T>` is `Arc`-refcounted like `Sender`/`Receiver`
                // above, for the same reason: a `Mutex<T>` captured into a
                // `spawn`ed task needs its own independent reference so the
                // source binding and the captured copy can each be freed
                // independently. When this clone instead moves a *fresh*
                // constructor/method result into a plain local (no separate
                // source binding survives), `emit_async_cleanup_source_
                // expression`'s matching `owned_mutex_expression` arm frees
                // the pre-retain reference right back off, so the net effect
                // is a plain move rather than a leaked extra reference.
                let retain = self.declare_libc_fn(
                    "tyrus_mutex_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.mutex.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args } if name == "MutexGuard" && args.len() == 1 => {
                // Unlike `Mutex<T>`, a `MutexGuard<T>` is a unique, move-only
                // resource (like `TcpStream` above): there is never a
                // scenario where both a source binding and a clone need to
                // independently outlive each other, so a plain store (moving
                // the one reference) is always correct.
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Apply { name, args } if name == "RwLock" && args.len() == 1 => {
                // `RwLock<T>` mirrors `Mutex<T>` exactly: `Arc`-refcounted,
                // retained here for the same capture-vs-fresh-constructor
                // reasoning (see `owned_rwlock_expression`).
                let retain = self.declare_libc_fn(
                    "tyrus_rwlock_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.rwlock.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "RwReadGuard" | "RwWriteGuard") && args.len() == 1 =>
            {
                // Unique, move-only resources, like `MutexGuard<T>` above.
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Named(name) if name == "Semaphore" => {
                // `Semaphore` mirrors `Mutex<T>`/`RwLock<T>` exactly: `Arc`-
                // refcounted, retained here for the same capture-vs-fresh-
                // constructor reasoning (see `owned_semaphore_expression`).
                let retain = self.declare_libc_fn(
                    "tyrus_semaphore_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.semaphore.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Named(name) if name == "HttpServer" => {
                // Refcounted like `Semaphore`: the frame takes its own
                // reference so releasing it later cannot free a handle the
                // caller still holds.
                let retain = self.declare_libc_fn(
                    "tyrus_http_server_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.http_server.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Named(name) if name == "ChildProcess" => {
                let retain = self.declare_libc_fn(
                    "tyrus_child_process_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.child_process.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Named(name) if name == "SemaphorePermit" => {
                // Unique, move-only resource, like `MutexGuard<T>` above.
                self.builder.build_store(destination, value).unwrap();
            }
            // The clone walker's half of what the drop walker now does for a
            // literal type: stored as whatever the literal is, so a literal
            // `string` has to be shared like any other rather than copied as
            // bytes that two values would then both consider theirs.
            Type::Lit(expr) => {
                let underlying = self.lit_underlying_type(expr);
                self.emit_async_clone_value_into(destination, value, &underlying)?;
            }
            Type::Str => {
                let cloned: BasicValueEnum<'ctx> = self
                    .emit_string_clone(value.into_struct_value(), "async.payload.string.clone")?;
                self.builder.build_store(destination, cloned).unwrap();
            }
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                let source = self
                    .builder
                    .build_alloca(self.llvm_type(&ty), "async.payload.string.array.source")
                    .unwrap();
                self.builder.build_store(source, value).unwrap();
                let clone = self.declare_libc_fn(
                    "tyrus_array_clone_strings",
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
            Type::Array(element) => {
                let source = self
                    .builder
                    .build_alloca(self.llvm_type(&ty), "async.payload.owned.array.source")
                    .unwrap();
                self.builder.build_store(source, value).unwrap();
                let clone_element = self.emit_async_array_element_clone(element)?;
                let element_size = self.llvm_type(element).size_of().ok_or_else(|| {
                    format!("error: async array element `{element}` must be sized")
                })?;
                let clone = self.declare_libc_fn(
                    "tyrus_array_clone_owned",
                    &[
                        pointer.into(),
                        pointer.into(),
                        // `u64` on both targets, like every array element size.
                        self.context.i64_type().into(),
                        pointer.into(),
                    ],
                    Some(self.context.i32_type().into()),
                );
                let status = self
                    .builder
                    .build_call(
                        clone,
                        &[
                            source.into(),
                            destination.into(),
                            element_size.into(),
                            clone_element.as_global_value().as_pointer_value().into(),
                        ],
                        "async.payload.owned.array.clone",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(status, "async payload", "async.payload.owned.array")?;
            }
            Type::Optional(inner) => {
                let source = value.into_pointer_value();
                if source.is_null() {
                    self.builder.build_store(destination, source).unwrap();
                    return Ok(());
                }
                let function = self
                    .builder
                    .get_insert_block()
                    .unwrap()
                    .get_parent()
                    .unwrap();
                let clone = self
                    .context
                    .append_basic_block(function, "async.optional.clone");
                let empty = self
                    .context
                    .append_basic_block(function, "async.optional.empty");
                let merge = self
                    .context
                    .append_basic_block(function, "async.optional.merge");
                let present = self
                    .builder
                    .build_is_not_null(source, "async.optional.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, clone, empty)
                    .unwrap();
                self.builder.position_at_end(clone);
                let cloned = self.heap_alloc(self.llvm_type(inner), "async.optional.value")?;
                let loaded = self
                    .builder
                    .build_load(self.llvm_type(inner), source, "async.optional.source")
                    .unwrap();
                self.emit_async_clone_value_into(cloned, loaded, inner)?;
                let cloned_block = self.builder.get_insert_block().unwrap();
                self.builder.build_unconditional_branch(merge).unwrap();
                self.builder.position_at_end(empty);
                self.builder.build_unconditional_branch(merge).unwrap();
                self.builder.position_at_end(merge);
                let result = self
                    .builder
                    .build_phi(pointer, "async.optional.result")
                    .unwrap();
                result.add_incoming(&[(&cloned, cloned_block), (&pointer.const_null(), empty)]);
                self.builder
                    .build_store(destination, result.as_basic_value())
                    .unwrap();
            }
            Type::Union(variants) => {
                let function = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .ok_or("internal: union clone outside a function")?;
                let source = self
                    .builder
                    .build_alloca(self.llvm_type(&ty), "async.union.source")
                    .unwrap();
                self.builder.build_store(source, value).unwrap();
                let tag = self.load_union_tag(variants, source)?;
                let union_type = self.union_llvm_type(variants);
                let destination_tag = self
                    .builder
                    .build_struct_gep(union_type, destination, 0, "async.union.destination.tag")
                    .map_err(|error| error.to_string())?;
                self.builder.build_store(destination_tag, tag).unwrap();
                // A union of literal types is entirely its tag, and the tag has
                // just been copied. There is no payload to walk and nothing a
                // constant could own.
                if Self::union_is_payload_free(variants) {
                    return Ok(());
                }
                let merge = self
                    .context
                    .append_basic_block(function, "async.union.clone.merge");
                let mut next = self.builder.get_insert_block().unwrap();
                for (index, variant) in variants.iter().enumerate() {
                    let clone = self
                        .context
                        .append_basic_block(function, "async.union.clone.variant");
                    let otherwise = if index + 1 == variants.len() {
                        merge
                    } else {
                        self.context
                            .append_basic_block(function, "async.union.clone.next")
                    };
                    self.builder.position_at_end(next);
                    let is_variant = self
                        .builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            tag,
                            self.context.i8_type().const_int(index as u64, false),
                            "async.union.clone.matches",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(is_variant, clone, otherwise)
                        .unwrap();
                    self.builder.position_at_end(clone);
                    let source_value = self.load_union_payload(
                        variants,
                        source,
                        variant,
                        "async.union.clone.source",
                    )?;
                    let destination_value = self.union_payload_slot(
                        variants,
                        destination,
                        variant,
                        "async.union.clone.destination",
                    )?;
                    self.emit_async_clone_value_into(destination_value, source_value, variant)?;
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(merge).unwrap();
                    }
                    next = otherwise;
                }
                self.builder.position_at_end(merge);
            }
            // A handle is a pointer to something the runtime owns, with no
            // fields to walk. Copying the pointer is the whole clone, which is
            // what the frame already did for a handle it stored directly.
            Type::Named(ref name) if tyrus_core::native_handles::is_opaque_handle_name(name) => {
                self.builder
                    .build_store(destination, value)
                    .map_err(|error| error.to_string())?;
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
            // Same shape as `Named`/`Object` just above, positional rather than
            // named: without this, a tuple carrying an owned element (a
            // `string`) fell through to the catch-all below, which stores the
            // struct as-is — the literal/borrowed pointer inside it, never
            // cloned. The caller then believes it owns a fresh allocation
            // (this function's whole point) and frees that pointer at scope
            // exit, which is a `free` on a `@str`-style global constant, not a
            // heap chunk: `munmap_chunk(): invalid pointer`.
            Type::Tuple(elements) => {
                let tuple_type = self.llvm_type(&ty).into_struct_type();
                let tuple = value.into_struct_value();
                for (index, element_type) in elements.iter().enumerate() {
                    let element_type = self.resolve_type(element_type);
                    let element_value = self
                        .builder
                        .build_extract_value(
                            tuple,
                            index as u32,
                            &format!("async.payload.tuple.{index}.value"),
                        )
                        .map_err(|error| error.to_string())?;
                    let element_destination = self
                        .builder
                        .build_struct_gep(
                            tuple_type,
                            destination,
                            index as u32,
                            &format!("async.payload.tuple.{index}.slot"),
                        )
                        .map_err(|error| error.to_string())?;
                    self.emit_async_clone_value_into(
                        element_destination,
                        element_value,
                        &element_type,
                    )?;
                }
            }
            _ => {
                self.builder.build_store(destination, value).unwrap();
            }
        }
        Ok(())
    }

    /// A `void(dst, src)` function that deep-clones one element of `element`
    /// type. Generated once per type and reused; reads its source fully before
    /// writing, so `dst == src` is a supported way to give a shallow copy an
    /// allocation of its own.
    pub(super) fn emit_array_element_clone(
        &mut self,
        element: &Type,
    ) -> Result<FunctionValue<'ctx>, String> {
        self.emit_async_array_element_clone(element)
    }

    fn emit_async_array_element_clone(
        &mut self,
        element: &Type,
    ) -> Result<FunctionValue<'ctx>, String> {
        let element = self.resolve_type(element);
        let symbol = format!("__tyrus_clone_async_element_{}", mangle_type(&element));
        if let Some(function) = self.module.get_function(&symbol) {
            return Ok(function);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.module.add_function(
            &symbol,
            self.context
                .void_type()
                .fn_type(&[pointer.into(), pointer.into()], false),
            None,
        );
        let outer = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);
        let destination = function.get_nth_param(0).unwrap().into_pointer_value();
        let source = function.get_nth_param(1).unwrap().into_pointer_value();
        let value = self
            .builder
            .build_load(self.llvm_type(&element), source, "async.element.source")
            .unwrap();
        self.emit_async_clone_value_into(destination, value, &element)?;
        self.builder.build_return(None).unwrap();
        if let Some(outer) = outer {
            self.builder.position_at_end(outer);
        }
        Ok(function)
    }

    fn emit_async_array_element_drop(
        &mut self,
        element: &Type,
    ) -> Result<FunctionValue<'ctx>, String> {
        let element = self.resolve_type(element);
        let symbol = format!("__tyrus_drop_async_element_{}", mangle_type(&element));
        if let Some(function) = self.module.get_function(&symbol) {
            return Ok(function);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.module.add_function(
            &symbol,
            self.context.void_type().fn_type(&[pointer.into()], false),
            None,
        );
        let outer = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);
        let slot = function.get_first_param().unwrap().into_pointer_value();
        self.emit_async_drop_value_in_place(function, slot, &element)?;
        if !self.current_block_terminated() {
            self.builder.build_return(None).unwrap();
        }
        if let Some(outer) = outer {
            self.builder.position_at_end(outer);
        }
        Ok(function)
    }

    pub(super) fn emit_async_cleanup_source_expression(
        &mut self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        expression: &Expr,
    ) -> Result<(), String> {
        if matches!(expression.kind(), ExprKind::Null | ExprKind::None) {
            return Ok(());
        }
        let ty = self.resolve_type(ty);
        // Widening a bare value into `T?` registers a plan describing the *box*
        // that widening allocated, and the shortcut below releases the source
        // under it: the box, and nothing reachable through it. That is right
        // for a payload the clone moved into the destination and wrong for one
        // the clone retained. `HttpServer` is the second case, because the
        // frame slot takes a reference of its own, so the source box is left
        // holding a reference nothing will ever drop. Ninety-six bytes per server
        // started, hidden behind the box's own plan, which is why this runs
        // ahead of it and why the non-optional form was already correct.
        // Only the reference is released here; the box stays for the plan.
        if self.owned_http_server_expression(expression)
            && matches!(
                transparent_codegen_type(&ty),
                Type::Optional(inner)
                    if matches!(
                        transparent_codegen_type(inner),
                        Type::Named(name) if name == "HttpServer"
                    )
            )
        {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let function = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
                .ok_or("internal: optional server cleanup outside function")?;
            let box_pointer = value.into_pointer_value();
            let release = self
                .context
                .append_basic_block(function, "async.source.http_server.release");
            let next = self
                .context
                .append_basic_block(function, "async.source.http_server.next");
            let present = self
                .builder
                .build_is_not_null(box_pointer, "async.source.http_server.present")
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let server = self
                .builder
                .build_load(pointer, box_pointer, "async.source.http_server")
                .map_err(|error| error.to_string())?
                .into_pointer_value();
            let free = self.declare_libc_fn("tyrus_http_server_free", &[pointer.into()], None);
            self.builder.build_call(free, &[server.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        // An exact pending entry is the authoritative ownership description of
        // this source. The clone now owns an independent copy, so release the
        // source under its recorded plan and stop: reconstructing the release
        // from expression shape loses distinctions such as an optional box
        // that owns its string payload versus one that only owns the box.
        if let Some(plan) = self.take_owned_native_result(value) {
            self.emit_owned_native_release(value, &ty, &plan);
            return Ok(());
        }
        // Reference-counted native handles cross an async function boundary
        // by move. The callee's frame adopts the reference passed in, so an
        // identifier source must stop owning that same reference immediately.
        // Zeroing the caller's slot also makes unconditional frame/scope drop
        // glue harmless; for an owned async local, clear its initialization
        // bit as well. Without this transfer, `producer(tx)` left both frames
        // dropping one Sender reference and raced into Arc use-after-free.
        if async_ref_counted_native_handle(&ty) {
            if let ExprKind::Ident(name) = expression.kind() {
                if let Some((slot, _)) = self.load_var(name) {
                    self.mark_async_frame_slot_uninitialized(slot);
                    self.builder
                        .build_store(
                            slot,
                            self.context
                                .ptr_type(inkwell::AddressSpace::default())
                                .const_null(),
                        )
                        .unwrap();
                }
                return Ok(());
            }
            // Only an identifier transfers an existing binding's reference
            // into the callee. A constructor or another fresh expression was
            // retained while being copied into the destination frame, so its
            // original reference still has to reach the type-specific cleanup
            // below. Returning here leaked one Arc allocation for every
            // Mutex, RwLock, and Semaphore constructed inside an async frame.
        }
        let removed_direct = false;
        // `value` is not always the same SSA register the call itself
        // registered: reloaded out of a box (the recursive `Type::Optional`
        // arm below, for a bare value boxed into `T?`) or out of a `??`'s
        // phi, it is a different register holding the same runtime pointer,
        // so the direct forget above never matches it by identity. The
        // pending entry then survives to be swept and freed a second time —
        // this once double-freed `const label: string? = "a".toUpperCase();`
        // for exactly that reason. Falling back to a type-keyed removal, the
        // same way `owned_user_function_call` already does for a user
        // function's own owned result, covers a native method call too: any
        // expression `async_owned_string_expression` already treats as
        // provably an allocation is about to be freed by shape below, so its
        // registration (if the direct forget missed it) must go now as well.
        if !removed_direct
            && (self.owned_user_function_call(expression)
                || self.async_owned_string_expression(expression)
                || self.owned_algorithm_method_call(expression))
        {
            if let Some(index) = self
                .pending_owned_native_results
                .iter()
                .rposition(|(_, pending_type, _)| self.resolve_type(pending_type) == ty)
            {
                self.pending_owned_native_results.remove(index);
            }
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let transfers_native_handle = match transparent_codegen_type(&ty) {
            Type::Apply { name, args }
                if args.len() == 1
                    && matches!(
                        name.as_str(),
                        "Sender"
                            | "Receiver"
                            | "Mutex"
                            | "MutexGuard"
                            | "RwLock"
                            | "RwReadGuard"
                            | "RwWriteGuard"
                    ) =>
            {
                true
            }
            Type::Named(name)
                if matches!(
                    name.as_str(),
                    "DigestStream"
                        | "TcpStream"
                        | "TcpListener"
                        | "UdpSocket"
                        | "Semaphore"
                        | "SemaphorePermit"
                ) =>
            {
                true
            }
            _ => false,
        };
        if transfers_native_handle {
            if let ExprKind::Ident(name) = expression.kind() {
                if self.async_frame_owns_value(name) {
                    // The async callee stored this exact handle in its own
                    // frame. The checker has already made the source binding
                    // unusable after the move, so its frame slot must stop
                    // claiming the same reference before either frame drops.
                    self.mark_async_frame_value_initialized(name, false);
                } else if !self.async_results.is_empty() {
                    // A captured parameter is borrowed from the closure
                    // environment, whose destructor remains its owner. The
                    // callee stored the same handle, so give that frame an
                    // independent reference instead of trying to transfer a
                    // capture slot the environment itself owns.
                    let retain = match transparent_codegen_type(&ty) {
                        Type::Apply { name, args }
                            if args.len() == 1
                                || (args.len() == 2
                                    && matches!(
                                        name.as_str(),
                                        "DuplexStream" | "TransformStream"
                                    )) =>
                        {
                            match name.as_str() {
                                "Sender" => Some("tyrus_channel_sender_retain"),
                                "Receiver" => Some("tyrus_channel_receiver_retain"),
                                "ReadableStream" => Some("tyrus_readable_stream_retain"),
                                "WritableStream" => Some("tyrus_writable_stream_retain"),
                                "DuplexStream" => Some("tyrus_duplex_stream_retain"),
                                "TransformStream" => Some("tyrus_transform_stream_retain"),
                                "Mutex" => Some("tyrus_mutex_retain"),
                                "RwLock" => Some("tyrus_rwlock_retain"),
                                _ => None,
                            }
                        }
                        Type::Named(name) if name == "Semaphore" => Some("tyrus_semaphore_retain"),
                        Type::Named(name) if name == "ChildProcess" => {
                            Some("tyrus_child_process_retain")
                        }
                        _ => None,
                    };
                    if let Some(retain) = retain {
                        let retain =
                            self.declare_libc_fn(retain, &[pointer.into()], Some(pointer.into()));
                        self.builder
                            .build_call(retain, &[value.into_pointer_value().into()], "")
                            .unwrap();
                    }
                } else {
                    self.dispose_owned_native_binding(name);
                }
                return Ok(());
            }
        }
        match transparent_codegen_type(&ty) {
            Type::Apply { name, args }
                if (name == "Promise" || name == "JoinHandle")
                    && args.len() == 1
                    && (self.owned_promise_expression(expression)
                        || self.owned_join_handle_expression(expression)) =>
            {
                let free = self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            // `Mutex<T>` mirrors the `Promise`/`JoinHandle` arm above for the
            // same reason: `emit_async_clone_value_into` always retains a
            // `Mutex<T>` clone, which is correct for capturing an *existing*
            // binding into a `spawn`ed closure (source and clone each need
            // their own reference) but leaves a fresh constructor call's
            // pre-retain reference — this `value` — with nowhere left to go
            // when the destination is a plain local instead. Freeing it here
            // turns that case back into a plain move.
            Type::Apply { name, args }
                if name == "Mutex"
                    && args.len() == 1
                    && self.owned_mutex_expression(expression) =>
            {
                let free = self.declare_libc_fn("tyrus_mutex_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            // `RwLock<T>` mirrors `Mutex<T>` above for the same reason.
            Type::Apply { name, args }
                if name == "RwLock"
                    && args.len() == 1
                    && self.owned_rwlock_expression(expression) =>
            {
                let free = self.declare_libc_fn("tyrus_rwlock_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            // `Semaphore` mirrors `Mutex<T>`/`RwLock<T>` above for the same
            // reason.
            Type::Named(name)
                if name == "Semaphore" && self.owned_semaphore_expression(expression) =>
            {
                let free = self.declare_libc_fn("tyrus_semaphore_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            // `HttpServer` mirrors `Semaphore` above for the same reason. The
            // frame retains the handle on its way into a slot, which is what a
            // capture of an existing binding needs, and leaves a fresh
            // `app.start(...)`'s own reference (this `value`) with nowhere
            // left to go when the destination is a local instead. Freeing it
            // here turns that case back into a plain move. Ninety-six bytes per
            // server started, which is what `spawn_http_server`'s `Arc` costs.
            Type::Named(name)
                if name == "HttpServer" && self.owned_http_server_expression(expression) =>
            {
                let free = self.declare_libc_fn("tyrus_http_server_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            // `removed_direct` alone already proves this exact value was
            // independently registered as an owned allocation elsewhere
            // (identity-matched above) — a source expression this predicate
            // does not otherwise recognize, such as a template literal
            // (`` `Hello, ${name}!` ``, which registers its own result at
            // construction but whose shape `async_owned_string_expression`
            // never learned), still needs freeing here, not silently
            // forgotten.
            Type::Str if removed_direct || self.async_owned_string_expression(expression) => {
                self.emit_string_release(value.into_struct_value())
                    .expect("releasing an async temporary is always emittable");
            }
            // A native crypto call returning a claims aggregate
            // (`jwt.verify(...)`) is neither a user function nor an array
            // method, so neither predicate above recognizes it. It also never
            // leaves a pending registration to identity-match: inside an async
            // function `record_owned_native_result` is a no-op by design,
            // because a value *moved* into the frame must not be freed at its
            // source. This aggregate is not moved — `emit_async_clone_value_
            // into` `strdup`s each string field — so the original buffers from
            // `tyrus_json_document_get_string` leak unless freed right here.
            _ if (self.owned_user_function_call(expression)
                || self.owned_array_method_call(expression)
                || self.owned_crypto_claims_call(expression))
                && self.async_owned_value_supported(&ty) =>
            {
                self.emit_owned_native_value_free(value, &ty);
            }
            Type::Optional(_) if self.async_owned_array_removal(expression) => {
                self.emit_owned_native_value_free(value, &ty);
            }
            // `Receiver.tryRecv()` hands back the very box `trySend` allocated
            // for the message — a real `T?`, which is why the arm below (for a
            // bare value boxed *here*) skips it, and why nothing was freeing
            // it: the frame clones the box and releases the clone, leaving the
            // original with no owner. Eight bytes per receive.
            //
            // Released through the ordinary drop glue rather than a bare
            // `free`, so a payload that owns memory has that released too and a
            // `Copy` one still costs nothing: the glue loads the box, drops the
            // value inside under its own type, then frees the box.
            //
            // Balanced because this runs only *after* the destination has been
            // cloned — that is what this function is for — and cloning a
            // `string` shares its buffer, taking a reference of its own. The
            // source's reference is then this one's to drop. A payload that
            // owns nothing (a literal over `.rodata`, any number) makes the
            // inner release a no-op through the same ownership bit that already
            // decides it everywhere else.
            Type::Optional(_) if self.owned_channel_receive_expression(expression) => {
                self.emit_owned_native_value_free(value, &ty);
            }
            // `tryLock`/`tryRead`/`tryWrite`/`tryAcquire` return a fresh
            // optional box around a unique guard. The frame clone allocates a
            // new box and plain-stores that unique pointer into it. Free only
            // the now-empty source container: deep-dropping it would release
            // the guard that the destination frame has just taken ownership
            // of, while leaving it allocated leaks one box per acquisition.
            Type::Optional(_) if self.owned_optional_sync_guard_expression(expression) => {
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            Type::Optional(inner)
                if !matches!(
                    self.expr_type_hint(expression)
                        .map(|source| self.resolve_type(&source)),
                    Some(Type::Optional(_))
                ) =>
            {
                let source = value.into_pointer_value();
                let function = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .ok_or("internal: optional argument cleanup outside function")?;
                let release = self
                    .context
                    .append_basic_block(function, "async.argument.optional.release");
                let next = self
                    .context
                    .append_basic_block(function, "async.argument.optional.next");
                let present = self
                    .builder
                    .build_is_not_null(source, "async.argument.optional.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                // The widening box owns its slot, while ownership of values inside
                // that slot depends on the source expression. Reuse the recursive,
                // expression-aware cleanup so dynamic object fields and array
                // elements are released without ever freeing literals or bindings
                // borrowed from another scope.
                let inner_type = self.resolve_type(inner);
                let inner_value = self
                    .builder
                    .build_load(
                        self.llvm_type(&inner_type),
                        source,
                        "async.argument.optional.inner",
                    )
                    .unwrap();
                self.emit_async_cleanup_source_expression(inner_value, &inner_type, expression)?;
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[source.into()], "").unwrap();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(next).unwrap();
                }
                self.builder.position_at_end(next);
            }
            Type::Array(element) if element.is_copy() => {
                // `removed_direct` alone already proves this exact value was
                // independently registered as an owned allocation elsewhere
                // (identity-matched above) — a native call this predicate
                // does not otherwise recognize, such as a `tyrus:crypto`
                // namespace method (`hmac.sha256(...)`, `digest.sha256(...)`),
                // still needs its buffer freed here, not silently forgotten.
                if removed_direct || self.async_owned_copy_array_expression(expression) {
                    let data = self
                        .builder
                        .build_extract_value(
                            value.into_struct_value(),
                            0,
                            "async.return.source.array.data",
                        )
                        .unwrap();
                    let free = self.declare_libc_fn("free", &[pointer.into()], None);
                    self.builder.build_call(free, &[data.into()], "").unwrap();
                }
            }
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                if let Some(mode) = self.async_string_array_ownership_mode(expression) {
                    let slot = self
                        .builder
                        .build_alloca(self.llvm_type(&ty), "async.return.source.string.array")
                        .unwrap();
                    self.builder.build_store(slot, value).unwrap();
                    if mode == 1 {
                        let array = value.into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "async.return.source.array.data")
                            .unwrap();
                        let free = self.declare_libc_fn("free", &[pointer.into()], None);
                        self.builder.build_call(free, &[data.into()], "").unwrap();
                    } else {
                        let drop_contents = self.declare_libc_fn(
                            "tyrus_array_drop_string_contents",
                            &[pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(drop_contents, &[slot.into()], "")
                            .unwrap();
                    }
                }
            }
            Type::Array(element) => {
                let ExprKind::ArrayLit(elements) = expression.kind() else {
                    return Ok(());
                };
                let array = value.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "async.return.source.array.data")
                    .unwrap()
                    .into_pointer_value();
                let element_type = self.resolve_type(element);
                let llvm_element = self.llvm_type(&element_type);
                for (index, element_expression) in elements.iter().enumerate() {
                    let element_pointer = unsafe {
                        self.builder
                            .build_gep(
                                llvm_element,
                                data,
                                &[self.context.i64_type().const_int(index as u64, false)],
                                "async.return.source.array.element",
                            )
                            .unwrap()
                    };
                    let element_value = self
                        .builder
                        .build_load(
                            llvm_element,
                            element_pointer,
                            "async.return.source.array.element.value",
                        )
                        .unwrap();
                    self.emit_async_cleanup_source_expression(
                        element_value,
                        &element_type,
                        element_expression,
                    )?;
                }
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[data.into()], "").unwrap();
            }
            Type::Union(variants) if matches!(expression.kind(), ExprKind::ObjectLit(_)) => {
                // A discriminated object literal widened to a union has one
                // statically known payload. Clone-before-return preserves that
                // payload for the caller; release the original payload here so
                // its field-level pending results cannot escape into codegen of
                // the next function (where their SSA values would not dominate).
                let concrete = self.union_variant_for_expr(expression, variants);
                let source = self
                    .builder
                    .build_alloca(self.llvm_type(&ty), "union.return.source")
                    .unwrap();
                self.builder.build_store(source, value).unwrap();
                let payload = self.load_union_payload(
                    variants,
                    source,
                    &concrete,
                    "union.return.source.payload",
                )?;
                if let Some(index) =
                    self.pending_owned_native_results
                        .iter()
                        .rposition(|(_, pending_type, _)| {
                            self.resolve_type(pending_type) == self.resolve_type(&concrete)
                        })
                {
                    let (_, _, plan) = self.pending_owned_native_results.remove(index);
                    self.emit_owned_native_release(payload, &concrete, &plan);
                }
            }
            Type::Named(_) | Type::Object(_) => {
                // An `ObjectUpdate` (`{ ...base, field: value }`) only owns
                // its *overridden* fields — the base's own fields are
                // aliased through it, not owned by this expression — which
                // `values.iter().find` below already expresses correctly: a
                // field absent from `values` finds nothing and is skipped.
                // Recognizing the shape at all is what was missing: this
                // walk only ever matched `ObjectLit`, so an update's own
                // override — most commonly a `T?` field boxed here, since
                // `emit_optional_box` never registers its own release —
                // reached no recursive cleanup and leaked.
                let values = match expression.kind() {
                    ExprKind::ObjectLit(values) => values,
                    ExprKind::ObjectUpdate { fields, .. } => fields,
                    _ => return Ok(()),
                };
                let fields = self
                    .async_object_fields(&ty)
                    .ok_or_else(|| format!("internal: async return object `{ty}` has no fields"))?;
                let object = value.into_struct_value();
                for (index, field) in fields.iter().enumerate() {
                    let Some((_, field_expression)) =
                        values.iter().find(|(name, _)| name == &field.name)
                    else {
                        continue;
                    };
                    let field_type = self.resolve_type(&field_storage_type(field));
                    if field_type.is_copy() {
                        continue;
                    }
                    let field_value = self
                        .builder
                        .build_extract_value(
                            object,
                            index as u32,
                            &format!("async.return.source.{}", field.name),
                        )
                        .unwrap();
                    self.emit_async_cleanup_source_expression(
                        field_value,
                        &field_type,
                        field_expression,
                    )?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn async_owned_array_removal(&mut self, expression: &Expr) -> bool {
        let ExprKind::MethodCall { object, method, .. } = expression.kind() else {
            return false;
        };
        if !matches!(method.as_str(), "pop" | "shift") {
            return false;
        }
        if !self.expr_type_hint(object).is_some_and(|ty| {
            matches!(
                transparent_codegen_type(&self.resolve_type(&ty)),
                Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str)
            )
        }) {
            return false;
        }
        tyrus_core::ast::place_root_ident(object).is_some_and(|name| {
            self.async_frame_string_array_ownership(name).is_some()
                || self.async_frame_owns_value(name)
        })
    }

    fn emit_async_object_payload_drop(&mut self, ty: &Type) -> Result<FunctionValue<'ctx>, String> {
        let symbol = format!(
            "__tyrus_drop_async_payload_{}",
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

    pub(super) fn emit_async_drop_value_in_place(
        &mut self,
        function: FunctionValue<'ctx>,
        slot: PointerValue<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let ty = self.resolve_type(ty);
        // `Result<T, E>` uses the tagged-union layout. Dispatch its drop glue
        // through the same variant walker so only the active payload is
        // released. Without this normalization, deep cleanup treated Result
        // as an unknown aggregate and silently left its payload untouched.
        let result_union = match transparent_codegen_type(&ty) {
            Type::Result { success, error } => Some(Type::Union(vec![
                success.as_ref().clone(),
                error.as_ref().clone(),
            ])),
            _ => None,
        };
        let drop_ty = result_union.as_ref().unwrap_or(&ty);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match transparent_codegen_type(drop_ty) {
            Type::Named(name) if name == "DigestStream" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.digest.stream")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release = self
                    .context
                    .append_basic_block(function, "drop.digest.stream");
                let next = self
                    .context
                    .append_basic_block(function, "drop.digest.stream.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.digest.stream.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free = self.declare_libc_fn(
                    "tyrus_crypto_digest_stream_free",
                    &[pointer.into()],
                    None,
                );
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            Type::Named(name) if name == "TcpStream" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.tcp.stream")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release = self.context.append_basic_block(function, "drop.tcp.stream");
                let next = self
                    .context
                    .append_basic_block(function, "drop.tcp.stream.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.tcp.stream.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free =
                    self.declare_libc_fn("tyrus_net_tcp_stream_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            Type::Apply { name, args } if name == "Sender" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.sender")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free =
                    self.declare_libc_fn("tyrus_channel_sender_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args } if name == "Receiver" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.receiver")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free =
                    self.declare_libc_fn("tyrus_channel_receiver_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "ReadableStream" | "WritableStream")
                    && args.len() == 1 =>
            {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.stream")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let symbol = if name == "ReadableStream" {
                    "tyrus_readable_stream_free"
                } else {
                    "tyrus_writable_stream_free"
                };
                let free = self.declare_libc_fn(symbol, &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                    && args.len() == 2 =>
            {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.composite_stream")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let symbol = if name == "DuplexStream" {
                    "tyrus_duplex_stream_free"
                } else {
                    "tyrus_transform_stream_free"
                };
                let free = self.declare_libc_fn(symbol, &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args } if name == "Mutex" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.mutex")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn("tyrus_mutex_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args } if name == "MutexGuard" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.mutex_guard")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let unlock =
                    self.declare_libc_fn("tyrus_mutex_guard_unlock", &[pointer.into()], None);
                self.builder
                    .build_call(unlock, &[value.into()], "")
                    .unwrap();
            }
            Type::Apply { name, args } if name == "RwLock" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.rwlock")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn("tyrus_rwlock_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args } if name == "RwReadGuard" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.rwlock_read_guard")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let unlock =
                    self.declare_libc_fn("tyrus_rwlock_read_guard_unlock", &[pointer.into()], None);
                self.builder
                    .build_call(unlock, &[value.into()], "")
                    .unwrap();
            }
            Type::Apply { name, args } if name == "RwWriteGuard" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.rwlock_write_guard")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let unlock = self.declare_libc_fn(
                    "tyrus_rwlock_write_guard_unlock",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(unlock, &[value.into()], "")
                    .unwrap();
            }
            Type::Named(name) if name == "Semaphore" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.semaphore")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn("tyrus_semaphore_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Named(name) if name == "HttpServer" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.http_server")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                // Releasing the handle does not stop the server: it drops one
                // reference, and a program that wanted the server stopped says
                // so with `close()`.
                let free = self.declare_libc_fn("tyrus_http_server_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Named(name) if name == "ChildProcess" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.child_process")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free =
                    self.declare_libc_fn("tyrus_child_process_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            // Unlike the router below, a response is a handle the program
            // *can* give up, with `close()`. The two cannot both free it, so
            // `close()` gives its ownership up where it stands: it writes a
            // null back into the slot and clears the initialization bit, which
            // is what keeps this arm from running at all on that path, and
            // `tyrus_http_client_response_free` ignores a null besides.
            // Without this arm, every response a program read and did not
            // explicitly close leaked, which is every response in the
            // documentation, since `close()` appears nowhere in it.
            Type::Named(name)
                if matches!(
                    name.as_str(),
                    "HttpClientResponse" | "HttpClientStreamResponse"
                ) =>
            {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.http_response")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn(
                    if name == "HttpClientResponse" {
                        "tyrus_http_client_response_free"
                    } else {
                        "tyrus_http_client_stream_response_free"
                    },
                    &[pointer.into()],
                    None,
                );
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Named(name) if name == "HttpRouter" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.http_router")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn("tyrus_http_router_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Named(name) if name == "SemaphorePermit" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.semaphore_permit")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release =
                    self.declare_libc_fn("tyrus_semaphore_permit_release", &[pointer.into()], None);
                self.builder
                    .build_call(release, &[value.into()], "")
                    .unwrap();
            }
            Type::Named(name) if name == "TcpListener" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.tcp.listener")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release = self
                    .context
                    .append_basic_block(function, "drop.tcp.listener");
                let next = self
                    .context
                    .append_basic_block(function, "drop.tcp.listener.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.tcp.listener.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free =
                    self.declare_libc_fn("tyrus_net_tcp_listener_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            Type::Named(name) if name == "UdpSocket" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.udp.socket")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release = self.context.append_basic_block(function, "drop.udp.socket");
                let next = self
                    .context
                    .append_basic_block(function, "drop.udp.socket.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.udp.socket.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free =
                    self.declare_libc_fn("tyrus_net_udp_socket_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            // A literal type is stored as whatever its literal is, which
            // `llvm_type` and `type_layout` have always resolved through
            // `lit_underlying_type` while the two walkers here did not. So a
            // `kind: "failed"` field was laid out as a `string`, decoded into an
            // allocated one, and then released by nobody: one string per
            // discriminated union read back from JSON. `async_owned_value_
            // supported` already answers `true` for `Type::Lit`, which is what
            // made the omission a leak rather than a refusal.
            Type::Lit(expr) => {
                let underlying = self.lit_underlying_type(expr);
                self.emit_async_drop_value_in_place(function, slot, &underlying)?;
            }
            Type::Str => {
                // Loads the whole string and releases it through its ownership
                // bit, rather than loading the first eight bytes as a pointer
                // and freeing those. The old shape assumed field zero is always
                // an address; it is text in a value that carries its own, and
                // `free` on `"alpha,be"` is what that assumption looks like
                // when it is wrong.
                let value = self
                    .builder
                    .build_load(self.string_abi_type(), slot, "async.payload.drop.string")
                    .map_err(|error| error.to_string())?
                    .into_struct_value();
                self.emit_string_release(value)?;
            }
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                let drop_array = self.declare_libc_fn(
                    "tyrus_array_drop_string_contents",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(drop_array, &[slot.into()], "")
                    .unwrap();
            }
            Type::Array(element) if element.is_copy() => {
                let array = self
                    .builder
                    .build_load(self.llvm_type(&ty), slot, "async.payload.drop.copy.array")
                    .unwrap()
                    .into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "async.payload.drop.copy.array.data")
                    .unwrap();
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[data.into()], "").unwrap();
            }
            Type::Array(element) => {
                let drop_element = self.emit_async_array_element_drop(element)?;
                let element_size = self.llvm_type(element).size_of().ok_or_else(|| {
                    format!("error: async array element `{element}` must be sized")
                })?;
                // The runtime takes this width as `u64` on both targets, not
                // `usize`: element sizes travel at a fixed width so the array
                // helpers keep one signature everywhere. Declaring it as
                // `usize` made the call pass an `i64` into an `i32` parameter
                // on wasm, which LLVM rejects.
                let drop_contents = self.declare_libc_fn(
                    "tyrus_array_drop_owned_contents",
                    &[
                        pointer.into(),
                        self.context.i64_type().into(),
                        pointer.into(),
                    ],
                    None,
                );
                self.builder
                    .build_call(
                        drop_contents,
                        &[
                            slot.into(),
                            element_size.into(),
                            drop_element.as_global_value().as_pointer_value().into(),
                        ],
                        "",
                    )
                    .unwrap();
            }
            Type::Optional(inner) => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.optional")
                    .unwrap()
                    .into_pointer_value();
                let release = self.context.append_basic_block(function, "drop.optional");
                let next = self
                    .context
                    .append_basic_block(function, "drop.optional.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.optional.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                self.emit_async_drop_value_in_place(function, value, inner)?;
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            Type::Union(variants) if Self::union_is_payload_free(variants) => {
                // Every variant is a constant, so nothing here owns anything.
            }
            Type::Union(variants) => {
                let tag = self.load_union_tag(variants, slot)?;
                let merge = self
                    .context
                    .append_basic_block(function, "drop.union.merge");
                let mut next = self.builder.get_insert_block().unwrap();
                for (index, variant) in variants.iter().enumerate() {
                    let release = self
                        .context
                        .append_basic_block(function, "drop.union.variant");
                    let otherwise = if index + 1 == variants.len() {
                        merge
                    } else {
                        self.context.append_basic_block(function, "drop.union.next")
                    };
                    self.builder.position_at_end(next);
                    let is_variant = self
                        .builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            tag,
                            self.context.i8_type().const_int(index as u64, false),
                            "drop.union.matches",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(is_variant, release, otherwise)
                        .unwrap();
                    self.builder.position_at_end(release);
                    let variant_slot =
                        self.union_payload_slot(variants, slot, variant, "drop.union.payload")?;
                    self.emit_async_drop_value_in_place(function, variant_slot, variant)?;
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(merge).unwrap();
                    }
                    next = otherwise;
                }
                self.builder.position_at_end(merge);
            }
            // Dropping a handle frees nothing here: what it points at belongs
            // to the runtime, and the program releases it explicitly, the way
            // `server.close()` does. This mirrors the frame that stores a bare
            // handle and releases none of it.
            //
            // Only for a handle the program can actually give up. The arms
            // above are the handles with no such call, and `HttpRouter` is the
            // one that taught the difference: it has no `close()`, so falling
            // through to here left it with no owner at all, which cost a leak
            // per router created in an `async` function. Reaching this arm is a
            // claim that some other call releases the handle, not a default.
            Type::Named(ref name) if tyrus_core::native_handles::is_opaque_handle_name(name) => {}
            Type::Named(_) | Type::Object(_) => {
                let fields = self.async_object_fields(&ty).ok_or_else(|| {
                    format!("internal: async object payload `{ty}` has no fields")
                })?;
                let object_type = self.llvm_type(&ty).into_struct_type();
                for (index, field) in fields.iter().enumerate() {
                    let field_type = self.resolve_type(&field_storage_type(field));
                    if self.is_copy_for_async(&field_type) {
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
            // Same shape as `Named`/`Object` just above, positional rather
            // than named: a tuple built by `Map.entries()` (a `string` key
            // paired with a `Copy` value, say) is the first caller of this —
            // nothing walked a `Type::Tuple` to release an owned element
            // before.
            Type::Tuple(elements) => {
                let tuple_type = self.llvm_type(&ty).into_struct_type();
                for (index, element_type) in elements.iter().enumerate() {
                    let element_type = self.resolve_type(element_type);
                    if element_type.is_copy() {
                        continue;
                    }
                    let element_slot = self
                        .builder
                        .build_struct_gep(
                            tuple_type,
                            slot,
                            index as u32,
                            &format!("async.payload.drop.tuple.{index}.slot"),
                        )
                        .map_err(|error| error.to_string())?;
                    self.emit_async_drop_value_in_place(function, element_slot, &element_type)?;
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
    /// Emit the shutdown call that closes the program's asynchronous lifetime.
    ///
    /// `main` owns that lifetime: once it returns, any task still pending is
    /// cancelled rather than awaited. The runtime reports abandoned work on
    /// stderr from here, so a missing `join` is visible instead of silent.
    pub(super) fn emit_runtime_shutdown(&mut self) {
        let shutdown = self.declare_libc_fn("tyrus_runtime_shutdown", &[], None);
        self.builder.build_call(shutdown, &[], "").unwrap();
    }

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

    /// Emits a global `const` array as a constant buffer plus a constant
    /// header pointing at it, returning whether the promotion happened.
    ///
    /// Returns `Ok(false)` rather than failing when any element does not emit
    /// to an LLVM constant. The analysis that selected this declaration is
    /// syntactic — it recognizes literal shapes — and this is the check that
    /// the shapes actually produced constants, so the two disagreeing costs the
    /// optimization and never correctness.
    fn emit_constant_global_array(
        &mut self,
        name: &str,
        value: &Expr,
        ty: &Type,
        global: inkwell::values::GlobalValue<'ctx>,
    ) -> Result<bool, String> {
        let Type::Array(element) = transparent_codegen_type(ty).clone() else {
            return Ok(false);
        };
        let ExprKind::ArrayLit(elements) = value.kind() else {
            return Ok(false);
        };
        if elements.is_empty() {
            return Ok(false);
        }
        let element_ty = self.resolve_type(&element);
        let mut emitted = Vec::with_capacity(elements.len());
        for expression in elements {
            let element_value = self.emit_expr_as(expression, &element_ty)?;
            if !constant_basic_value(element_value) {
                return Ok(false);
            }
            emitted.push(element_value);
        }
        let data = match self.llvm_type(&element_ty) {
            BasicTypeEnum::IntType(int_type) => {
                let values: Vec<_> = emitted.iter().map(|v| v.into_int_value()).collect();
                int_type.const_array(&values)
            }
            BasicTypeEnum::FloatType(float_type) => {
                let values: Vec<_> = emitted.iter().map(|v| v.into_float_value()).collect();
                float_type.const_array(&values)
            }
            // A `string` element is `{ptr, i64}` whose pointer already refers to
            // a constant global, so the whole element is a constant expression
            // and the array of them is too.
            BasicTypeEnum::StructType(struct_type) => {
                let values: Vec<_> = emitted.iter().map(|v| v.into_struct_value()).collect();
                struct_type.const_array(&values)
            }
            _ => return Ok(false),
        };
        let data_global = self
            .module
            .add_global(data.get_type(), None, &format!("{name}.data"));
        data_global.set_initializer(&data);
        data_global.set_constant(true);
        data_global.set_linkage(inkwell::module::Linkage::Private);
        data_global.set_unnamed_addr(true);
        let header = self.llvm_type(ty).into_struct_type();
        let length = self
            .context
            .i64_type()
            .const_int(elements.len() as u64, false);
        // Capacity equals length, which is what the run-time construction
        // already produced. It is also the only honest answer: there is no
        // spare room after a constant buffer, and the checker rejects every
        // way of asking for more from a `const`.
        let initializer = header.const_named_struct(&[
            data_global.as_pointer_value().into(),
            length.into(),
            length.into(),
        ]);
        global.set_initializer(&initializer);
        global.set_constant(true);
        Ok(true)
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
        // A constant table needs no `main` at all: no `malloc`, no element
        // stores, no release. `escape_analysis` has already proved that nothing
        // in the program can move or grow this buffer, so it can be a constant
        // global the loader maps read-only.
        if self.constant_global_arrays.contains(stmt.span) {
            if let Some(value) = value {
                let resolved_ty = self.resolve_binding_type(ty, Some(value))?;
                if self.emit_constant_global_array(name, value, &resolved_ty, global)? {
                    // Nothing is registered as owned: the buffer is not an
                    // allocation, and the end of `main` must not free it.
                    self.discard_owned_native_result();
                    self.remember_main_continuation();
                    return Ok(());
                }
            }
        }
        // Deferred initialization keeps the global's zero initializer until the
        // first assignment (guaranteed before any read by the checker).
        if let Some(value) = value {
            let resolved_ty = self.resolve_binding_type(ty, Some(value))?;
            let emitted = self.emit_expr_as(value, &resolved_ty)?;
            self.builder
                .build_store(global.as_pointer_value(), emitted)
                .unwrap();
            self.transfer_owned_native_result(name, emitted);
            if matches!(value.kind(), ExprKind::ArrayLit(_))
                && matches!(transparent_codegen_type(&resolved_ty), Type::Array(element) if element.is_copy())
            {
                self.mark_owned_synchronous_value(name);
            }
            self.discard_owned_native_result();
        }
        self.remember_main_continuation();
        Ok(())
    }

    pub(super) fn finish_main(&mut self) {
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
            self.emit_owned_native_cleanups_in_scope(0, None);
            self.emit_runtime_shutdown();
            self.builder
                .build_return(Some(&self.context.i32_type().const_zero()))
                .unwrap();
        }
    }
}

/// Whether an emitted value is an LLVM constant, across the shapes an array
/// element can take.
fn constant_basic_value(value: BasicValueEnum<'_>) -> bool {
    match value {
        BasicValueEnum::IntValue(v) => v.is_const(),
        BasicValueEnum::FloatValue(v) => v.is_const(),
        BasicValueEnum::StructValue(v) => v.is_const(),
        BasicValueEnum::PointerValue(v) => v.is_const(),
        BasicValueEnum::ArrayValue(v) => v.is_const(),
        BasicValueEnum::VectorValue(v) => v.is_const(),
        BasicValueEnum::ScalableVectorValue(v) => v.is_const(),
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

/// Whether each `return` in this function hands the caller a container it must
/// release, or `None` if the body has a shape this pass does not understand.
///
/// A `Map` and a `Set` are shared handles rather than copied values, so the
/// caller may release one only when the callee allocated it — answering yes
/// for a function that returns a *borrowed* one, `(m) => m`, frees a container
/// its caller still owns. `returns_owned_container` (every bit true) and
/// `returns_conditionally_owned_container` (a genuine mix) are both built on
/// this, so the "is this one return owned" question is answered exactly once.
///
/// Conservative by construction, in two ways. First, whitelisted rather than
/// excluded: an unrecognised statement, loop, `try`, `switch`, or `match`
/// answers `None` rather than guessing, so a variant added later is refused
/// automatically instead of silently mishandled. Second, an `if`'s two
/// branches are walked with their *own* copy of what is owned so far, so a
/// name that allocates in one branch and does not in a sibling can never be
/// conflated — each `return` is classified against the bindings actually in
/// scope at that exact point, not a set merged across branches that never
/// execute together.
/// A `return`'s provenance, classified per branch by
/// `returns_owned_container_analysis`. `Forwarded` is distinct from `Owned`:
/// its ownership is only known at runtime, through the `tyrus.return.owned`
/// bit the forwarded-from call itself already carries — see
/// `emit_conditional_return_owned_bit`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReturnOwnership {
    Owned,
    Borrowed,
    Forwarded,
}

fn returns_owned_container_analysis(
    params: &[Param],
    body: &[Stmt],
    owned_returning_fns: &HashSet<String>,
    conditionally_owned_returning_fns: &HashSet<String>,
) -> Option<Vec<ReturnOwnership>> {
    fn allocates(expr: &Expr, owned_returning_fns: &HashSet<String>) -> bool {
        matches!(
            expr.kind(),
            ExprKind::NewMap { .. } | ExprKind::NewSet { .. }
        ) || matches!(expr.kind(), ExprKind::FnCall { callee, .. } if owned_returning_fns.contains(callee))
            // A `tyrus:algorithm` constructor allocates exactly as `NewMap`
            // and `NewSet` do; by this point the callee is the runtime symbol
            // the import resolved to, not the public name.
            || matches!(expr.kind(), ExprKind::FnCall { callee, .. } if tyrus_core::algorithm::is_collection_constructor_target(callee))
    }

    fn forwards_conditional(
        expr: &Expr,
        conditionally_owned_returning_fns: &HashSet<String>,
    ) -> bool {
        matches!(expr.kind(), ExprKind::FnCall { callee, .. } if conditionally_owned_returning_fns.contains(callee))
    }

    fn shadows_param(params: &[Param], name: &str) -> bool {
        params
            .iter()
            .any(|param| matches!(&param.pattern, ParamPattern::Name(p) if p == name))
    }

    fn walk<'a>(
        body: &'a [Stmt],
        params: &[Param],
        owned_returning_fns: &HashSet<String>,
        conditionally_owned_returning_fns: &HashSet<String>,
        mut owned: HashSet<&'a str>,
        mut forwarded: HashSet<&'a str>,
        bits: &mut Vec<ReturnOwnership>,
    ) -> bool {
        for stmt in body {
            match stmt.kind() {
                StmtKind::Return(expr) => bits.push(match expr {
                    Some(expr) => match expr.kind() {
                        ExprKind::Ident(name) if owned.contains(name.as_str()) => {
                            ReturnOwnership::Owned
                        }
                        ExprKind::Ident(name) if forwarded.contains(name.as_str()) => {
                            ReturnOwnership::Forwarded
                        }
                        ExprKind::Ident(_) => ReturnOwnership::Borrowed,
                        _ if forwards_conditional(expr, conditionally_owned_returning_fns) => {
                            ReturnOwnership::Forwarded
                        }
                        _ if allocates(expr, owned_returning_fns) => ReturnOwnership::Owned,
                        _ => ReturnOwnership::Borrowed,
                    },
                    None => ReturnOwnership::Borrowed,
                }),
                StmtKind::VarDecl {
                    mutable: false,
                    name,
                    value: Some(value),
                    ..
                } => {
                    // A `let` is deliberately not tracked: it can be reassigned
                    // to a borrowed container, and this pass does not follow
                    // assignments. A name shadowing a parameter is excluded the
                    // same way, so the two can never be conflated by name.
                    if allocates(value, owned_returning_fns) && !shadows_param(params, name) {
                        owned.insert(name.as_str());
                        forwarded.remove(name.as_str());
                    } else if forwards_conditional(value, conditionally_owned_returning_fns)
                        && !shadows_param(params, name)
                    {
                        forwarded.insert(name.as_str());
                        owned.remove(name.as_str());
                    } else {
                        // Reusing a name that was owned from an enclosing scope
                        // for something that is not must drop it — a later
                        // `return` using that name must not inherit an outer
                        // binding's ownership through a same-named local that
                        // shadows it without allocating.
                        owned.remove(name.as_str());
                        forwarded.remove(name.as_str());
                    }
                }
                StmtKind::VarDecl { .. }
                | StmtKind::Assign { .. }
                | StmtKind::IndexAssign { .. }
                | StmtKind::FieldAssign { .. }
                | StmtKind::ArrayDestructure { .. }
                | StmtKind::ObjectDestructure { .. } => {}
                // An `if` is an *expression* here, so a statement-expression can
                // carry a whole branch — and a `return` inside it belongs to
                // this function. Descending with a *clone* of `owned` per
                // branch, rather than sharing one set, is what keeps a
                // fresh-in-one-branch, borrowed-in-the-other name from being
                // conflated; not descending at all was the previous, safer but
                // far more conservative behavior (this function refused
                // outright). Any other statement-expression is refused, same as
                // before.
                StmtKind::Expr(expr) => match expr.kind() {
                    ExprKind::MethodCall { .. } | ExprKind::FnCall { .. } => {}
                    ExprKind::If {
                        then_block,
                        else_block,
                        ..
                    } => {
                        if !walk(
                            then_block,
                            params,
                            owned_returning_fns,
                            conditionally_owned_returning_fns,
                            owned.clone(),
                            forwarded.clone(),
                            bits,
                        ) {
                            return false;
                        }
                        if let Some(else_block) = else_block {
                            if !walk(
                                else_block,
                                params,
                                owned_returning_fns,
                                conditionally_owned_returning_fns,
                                owned.clone(),
                                forwarded.clone(),
                                bits,
                            ) {
                                return false;
                            }
                        }
                    }
                    _ => return false,
                },
                _ => return false,
            }
        }
        true
    }

    let mut bits = Vec::new();
    walk(
        body,
        params,
        owned_returning_fns,
        conditionally_owned_returning_fns,
        HashSet::new(),
        HashSet::new(),
        &mut bits,
    )
    .then_some(bits)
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
        Item::BehaviorInterfaceDecl {
            methods, targets, ..
        } => {
            for target in targets {
                validate_codegen_type(target)?;
            }
            for method in methods {
                for param in &method.params {
                    validate_codegen_type(&param.ty)?;
                }
                validate_codegen_type(&method.ret_type)?;
                validate_codegen_stmts(&method.body)?;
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
                let payload = promise_payload_type(ret_type);
                if !matches!(ret_type, Type::Infer) && payload.is_none() {
                    return Err(
                        "error: async codegen requires a `Promise<T>` return type".to_string()
                    );
                }
                if name == "main"
                    && (!params.is_empty()
                        || payload.is_some_and(|payload| !matches!(payload, Type::Void)))
                {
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
    let _ = stmts;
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
        StmtKind::Defer { body, .. } => validate_codegen_stmts(body)?,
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
        StmtKind::FieldAssign { object, value, .. } => {
            validate_codegen_expr(object)?;
            validate_codegen_expr(value)?;
        }
        StmtKind::Return(None) | StmtKind::Break(None) | StmtKind::Continue => {}
        StmtKind::Break(Some(value)) => validate_codegen_expr(value)?,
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
            ..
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
            catch_type_span: _,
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
        ExprKind::Try(inner) => validate_codegen_expr(inner)?,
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
            // The same split `Item::FnDecl` makes, for the same reason: an
            // `async` body is checked by the async walk, which allows `await`,
            // and a synchronous one by the walk that refuses it. Without the
            // branch an async arrow that stayed an expression, rather than
            // being a named declaration, had its body read as synchronous, and
            // every `await` in it was reported as unimplemented codegen.
            if *is_async {
                validate_async_codegen_stmts(body)?;
            } else {
                validate_codegen_type(ret_type)?;
                validate_codegen_stmts(body)?;
            }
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
        ExprKind::ArrayRepeat { value, count } => {
            validate_codegen_expr(value)?;
            validate_codegen_expr(count)?;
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
        | ExprKind::Comptime(inner)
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
        ExprKind::ChainedComparison { terms, .. } => {
            for term in terms {
                validate_codegen_expr(term)?;
            }
        }
        ExprKind::TemplateLit(parts) => {
            for part in parts {
                if let TemplatePart::Expr(expr, _) = part {
                    validate_codegen_expr(expr)?;
                }
            }
        }
        ExprKind::CallValue {
            callee,
            args,
            type_args,
        } => {
            validate_codegen_expr(callee)?;
            for ty in type_args {
                validate_codegen_type(ty)?;
            }
            for arg in args {
                validate_codegen_expr(arg)?;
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
        ExprKind::Loop { body } => validate_codegen_stmts(body)?,
        ExprKind::In { key, object } => {
            validate_codegen_expr(key)?;
            validate_codegen_expr(object)?;
        }
        ExprKind::Range { start, end, .. } => {
            validate_codegen_expr(start)?;
            validate_codegen_expr(end)?;
        }
        ExprKind::Ident(_)
        | ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::DecimalLit(_)
        | ExprKind::StrLit(_)
        | ExprKind::RegexLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::Null
        | ExprKind::None
        | ExprKind::Borrow { .. }
        | ExprKind::Topic
        | ExprKind::Is { .. } => {}
    }
    Ok(())
}

fn validate_codegen_type(ty: &Type) -> Result<(), String> {
    match ty {
        Type::Apply { name, args }
            if matches!(
                name.as_str(),
                "Promise"
                    | "JoinHandle"
                    | "Sender"
                    | "Receiver"
                    | "Mutex"
                    | "MutexGuard"
                    | "RwLock"
                    | "RwReadGuard"
                    | "RwWriteGuard"
            ) =>
        {
            if args.len() == 1 {
                validate_codegen_type(&args[0])
            } else {
                Err(format!(
                    "error: `{name}` received {} type argument(s), but exactly 1 is required",
                    args.len()
                ))
            }
        }
        Type::Array(inner)
        | Type::Optional(inner)
        | Type::Ref(inner)
        | Type::MutRef(inner)
        | Type::Readonly(inner)
        | Type::Range(inner)
        | Type::KeyOf(inner) => validate_codegen_type(inner),
        Type::Result { success, error } => {
            validate_codegen_type(success)?;
            validate_codegen_type(error)
        }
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
        Type::BinaryHeap(value) => validate_codegen_type(value),
        Type::BinomialHeap(value) => validate_codegen_type(value),
        Type::UnionFind(value) => validate_codegen_type(value),
        Type::Counter(value) => validate_codegen_type(value),
        Type::Deque(value) => validate_codegen_type(value),
        Type::LinkedList(value) => validate_codegen_type(value),
        Type::DoubleLinkedList(value) => validate_codegen_type(value),
        Type::AvlTree(value) => validate_codegen_type(value),
        Type::RedBlackTree(value) => validate_codegen_type(value),
        Type::SplayTree(value) => validate_codegen_type(value),
        Type::Treap(value) => validate_codegen_type(value),
        Type::SortedSet(value) => validate_codegen_type(value),
        Type::SkipList(value) => validate_codegen_type(value),
        Type::SortedMap(key, value) => {
            validate_codegen_type(key)?;
            validate_codegen_type(value)
        }
        Type::Graph(node, weight) => {
            validate_codegen_type(node)?;
            validate_codegen_type(weight)
        }
        Type::FenwickTree
        | Type::BubbleSort
        | Type::SegmentTree
        | Type::SparseTable
        | Type::SegmentTreeLazy
        | Type::BitSet
        | Type::Trie
        | Type::BloomFilter
        | Type::SuffixTree
        | Type::Lca
        | Type::Hld
        | Type::Centroid
        | Type::Infer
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
        | Type::Decimal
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

pub(crate) fn promise_payload_type(ty: &Type) -> Option<&Type> {
    match ty {
        Type::Apply { name, args } if name == "Promise" && args.len() == 1 => args.first(),
        _ => None,
    }
}

pub(crate) fn join_handle_payload(ty: &Type) -> Option<&Type> {
    match ty {
        Type::Apply { name, args } if name == "JoinHandle" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn simple_async_statement_expression(statement: &Stmt) -> Option<&Expr> {
    match statement.kind() {
        StmtKind::VarDecl { value, .. } => value.as_ref(),
        StmtKind::Assign { value, .. }
        | StmtKind::Throw(value)
        | StmtKind::Expr(value)
        | StmtKind::ArrayDestructure { value, .. }
        | StmtKind::ObjectDestructure { value, .. } => Some(value),
        StmtKind::IndexAssign { .. } => None,
        StmtKind::Return(value) => value.as_ref(),
        _ => None,
    }
}

fn simple_async_statement_expression_mut(statement: &mut Stmt) -> Option<&mut Expr> {
    match &mut statement.kind {
        StmtKind::VarDecl { value, .. } => value.as_mut(),
        StmtKind::Assign { value, .. }
        | StmtKind::Throw(value)
        | StmtKind::Expr(value)
        | StmtKind::ArrayDestructure { value, .. }
        | StmtKind::ObjectDestructure { value, .. } => Some(value),
        StmtKind::IndexAssign { .. } => None,
        StmtKind::Return(value) => value.as_mut(),
        _ => None,
    }
}

fn assign_async_expression_ids(expression: &mut Expr, outer_index: usize, next: &mut usize) {
    *next += 1;
    expression.span = Span::new(
        usize::MAX,
        outer_index.wrapping_mul(65_537).wrapping_add(*next),
    );
    match &mut expression.kind {
        ExprKind::Await(dependency) => assign_async_expression_ids(dependency, outer_index, next),
        ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
            if let Some(initial) = initial {
                assign_async_expression_ids(initial, outer_index, next);
            }
        }
        ExprKind::TemplateLit(parts) => {
            for part in parts {
                if let TemplatePart::Expr(expression, _) = part {
                    assign_async_expression_ids(expression, outer_index, next);
                }
            }
        }
        ExprKind::ObjectLit(fields) => {
            for (_, value) in fields {
                assign_async_expression_ids(value, outer_index, next);
            }
        }
        ExprKind::ObjectUpdate { base, fields } => {
            assign_async_expression_ids(base, outer_index, next);
            for (_, value) in fields {
                assign_async_expression_ids(value, outer_index, next);
            }
        }
        ExprKind::ArrayLit(values) => {
            for value in values {
                assign_async_expression_ids(value, outer_index, next);
            }
        }
        ExprKind::ArrayRepeat { value, count } => {
            assign_async_expression_ids(value, outer_index, next);
            assign_async_expression_ids(count, outer_index, next);
        }
        ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
            assign_async_expression_ids(object, outer_index, next);
        }
        ExprKind::IndexAccess { object, index } => {
            assign_async_expression_ids(object, outer_index, next);
            assign_async_expression_ids(index, outer_index, next);
        }
        ExprKind::BinOp { left, right, .. }
        | ExprKind::Pipeline { left, right }
        | ExprKind::In {
            key: left,
            object: right,
        } => {
            assign_async_expression_ids(left, outer_index, next);
            assign_async_expression_ids(right, outer_index, next);
        }
        ExprKind::Range { start, end, .. } => {
            assign_async_expression_ids(start, outer_index, next);
            assign_async_expression_ids(end, outer_index, next);
        }
        ExprKind::ChainedComparison { terms, .. } => {
            for term in terms {
                assign_async_expression_ids(term, outer_index, next);
            }
        }
        ExprKind::Not(inner)
        | ExprKind::Neg(inner)
        | ExprKind::BitNot(inner)
        | ExprKind::PrefixIncr(inner)
        | ExprKind::PrefixDecr(inner)
        | ExprKind::PostfixIncr(inner)
        | ExprKind::PostfixDecr(inner)
        | ExprKind::Unwrap(inner)
        | ExprKind::Typeof(inner)
        | ExprKind::Try(inner)
        | ExprKind::Spread(inner)
        | ExprKind::TypeAssert { value: inner, .. }
        | ExprKind::ConstAssert(inner)
        | ExprKind::Comptime(inner) => assign_async_expression_ids(inner, outer_index, next),
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            assign_async_expression_ids(cond, outer_index, next);
            assign_async_expression_ids(then_expr, outer_index, next);
            assign_async_expression_ids(else_expr, outer_index, next);
        }
        ExprKind::OptionalMethodCall { object, args, .. }
        | ExprKind::MethodCall { object, args, .. } => {
            assign_async_expression_ids(object, outer_index, next);
            for argument in args {
                assign_async_expression_ids(argument, outer_index, next);
            }
        }
        ExprKind::FnCall { args, .. } => {
            for argument in args {
                assign_async_expression_ids(argument, outer_index, next);
            }
        }
        ExprKind::CallValue { callee, args, .. } => {
            assign_async_expression_ids(callee, outer_index, next);
            for argument in args {
                assign_async_expression_ids(argument, outer_index, next);
            }
        }
        ExprKind::If { cond, .. } => assign_async_expression_ids(cond, outer_index, next),
        // A `loop` body is a nested async block when it awaits; with no await
        // it has nothing to assign ids to. Either way nothing to do here.
        ExprKind::Loop { .. } => {}
        ExprKind::ArrowFn { .. }
        | ExprKind::StrLit(_)
        | ExprKind::RegexLit { .. }
        | ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::DecimalLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Null
        | ExprKind::None
        | ExprKind::Ident(_)
        | ExprKind::Topic
        | ExprKind::Borrow { .. }
        | ExprKind::Is { .. } => {}
    }
}

fn first_await_in_simple_async_statement(statement: &Stmt) -> Option<&Expr> {
    simple_async_statement_expression(statement).and_then(first_await_expression)
}

/// Whether a block suspends anywhere, including inside nested control flow. Used
/// to route a `finally` body that contains an `await` to the suspending path
/// instead of the inline one. Awaits inside nested arrow functions do not count,
/// because `first_await_expression` stops at function boundaries.
pub(crate) fn first_await_in_block(body: &[Stmt]) -> Option<&Expr> {
    let mut statements = Vec::new();
    collect_nested_async_block(body, &mut statements);
    statements
        .into_iter()
        .find_map(first_await_in_simple_async_statement)
}

fn collect_nested_async_statements<'a>(statement: &'a Stmt, statements: &mut Vec<&'a Stmt>) {
    match statement.kind() {
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            collect_nested_async_block(try_body, statements);
            collect_nested_async_block(catch_body, statements);
            if let Some(finally_body) = finally_body {
                collect_nested_async_block(finally_body, statements);
            }
        }
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::ForOf { body, .. }
        | StmtKind::ForIn { body, .. } => collect_nested_async_block(body, statements),
        StmtKind::For {
            init, update, body, ..
        } => {
            statements.push(init);
            collect_nested_async_statements(init, statements);
            collect_nested_async_block(body, statements);
            statements.push(update);
            collect_nested_async_statements(update, statements);
        }
        StmtKind::Switch { cases, default, .. } => {
            for case in cases {
                collect_nested_async_block(&case.body, statements);
            }
            if let Some(default) = default {
                collect_nested_async_block(default, statements);
            }
        }
        StmtKind::Match { arms, default, .. } => {
            for arm in arms {
                collect_nested_async_block(&arm.body, statements);
            }
            if let Some(default) = default {
                collect_nested_async_block(default, statements);
            }
        }
        StmtKind::Expr(expression) => {
            if let ExprKind::If {
                then_block,
                else_block,
                ..
            } = expression.kind()
            {
                collect_nested_async_block(then_block, statements);
                if let Some(else_block) = else_block {
                    collect_nested_async_block(else_block, statements);
                }
            }
        }
        StmtKind::VarDecl { .. }
        | StmtKind::ArrayDestructure { .. }
        | StmtKind::ObjectDestructure { .. }
        | StmtKind::Assign { .. }
        | StmtKind::IndexAssign { .. }
        | StmtKind::FieldAssign { .. }
        | StmtKind::Return(_)
        | StmtKind::Break(_)
        | StmtKind::Continue
        | StmtKind::Throw(_)
        | StmtKind::Defer { .. } => {}
    }
}

fn collect_nested_async_block<'a>(body: &'a [Stmt], statements: &mut Vec<&'a Stmt>) {
    for nested in body {
        statements.push(nested);
        collect_nested_async_statements(nested, statements);
    }
}

fn direct_awaits_in_block(body: &[Stmt]) -> Option<Vec<(usize, Expr, AsyncNestedAwaitAction)>> {
    let direct = body
        .iter()
        .enumerate()
        .filter_map(|(index, statement)| match statement.kind() {
            StmtKind::Expr(expression) => match expression.kind() {
                ExprKind::Await(dependency) if first_await_expression(dependency).is_none() => {
                    Some((
                        index,
                        dependency.as_ref().clone(),
                        AsyncNestedAwaitAction::Discard,
                    ))
                }
                _ => None,
            },
            StmtKind::VarDecl {
                name,
                ty,
                value: Some(value),
                ..
            } => match value.kind() {
                ExprKind::Await(dependency) if first_await_expression(dependency).is_none() => {
                    Some((
                        index,
                        dependency.as_ref().clone(),
                        AsyncNestedAwaitAction::Binding {
                            name: name.clone(),
                            ty: ty.clone(),
                        },
                    ))
                }
                _ => None,
            },
            StmtKind::Assign {
                name,
                op: AssignOp::Assign,
                value,
            } => match value.kind() {
                ExprKind::Await(dependency) if first_await_expression(dependency).is_none() => {
                    Some((
                        index,
                        dependency.as_ref().clone(),
                        AsyncNestedAwaitAction::Assignment { name: name.clone() },
                    ))
                }
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    if body.iter().any(|statement| {
            !matches!(statement.kind(), StmtKind::Expr(expression) if matches!(expression.kind(), ExprKind::Await(_)))
                && !matches!(statement.kind(), StmtKind::VarDecl { value: Some(value), .. } if matches!(value.kind(), ExprKind::Await(_)))
                && !matches!(statement.kind(), StmtKind::Assign { op: AssignOp::Assign, value, .. } if matches!(value.kind(), ExprKind::Await(_)))
                && first_await_in_block(std::slice::from_ref(statement)).is_some()
        })
    {
        None
    } else {
        Some(direct)
    }
}

struct AsyncSwitchAwaitSlice {
    await_clause: usize,
    dependency: Expr,
    previous: Vec<Stmt>,
    before: Vec<Stmt>,
    after: Vec<Stmt>,
    action: AsyncNestedAwaitAction,
    first_in_clause: bool,
    final_in_clause: bool,
    entry_guard: Option<AsyncSwitchClauseGuard>,
}

#[derive(Clone)]
struct AsyncSwitchClauseGuard {
    condition: Expr,
    schedule_when_true: bool,
    outer_before: Vec<Stmt>,
    selected_before: Vec<Stmt>,
    bypass: Vec<Stmt>,
    repeat: bool,
    enter_before_condition: bool,
    repeat_update: Option<Box<Stmt>>,
    for_of: Option<AsyncSwitchClauseForOf>,
}

#[derive(Clone)]
struct AsyncSwitchClauseForOf {
    name: String,
    iterable: Expr,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum AsyncForOfSlotKey {
    Statement(usize),
    RecursiveControl(usize, usize),
    SwitchContext(usize),
    SwitchClause(usize, usize),
}

fn direct_awaits_in_switch(
    cases: &[SwitchCase],
    default: &Option<Vec<Stmt>>,
    default_index: Option<usize>,
) -> Option<Vec<AsyncSwitchAwaitSlice>> {
    let mut clauses = cases
        .iter()
        .map(|case| case.body.as_slice())
        .collect::<Vec<_>>();
    if let Some(default_body) = default {
        clauses.insert(default_index?, default_body);
    }
    let mut result = Vec::new();
    for (clause_index, body) in clauses.into_iter().enumerate() {
        let direct = direct_awaits_in_block(body);
        let (awaits, entry_guard, await_body, outer_after) = match direct {
            Some(awaits) if !awaits.is_empty() || first_await_in_block(body).is_none() => {
                (awaits, None, body.to_vec(), Vec::new())
            }
            _ => nested_if_awaits_in_switch_clause(body)
                .or_else(|| nested_while_awaits_in_switch_clause(body))
                .or_else(|| nested_do_while_awaits_in_switch_clause(body))
                .or_else(|| nested_for_awaits_in_switch_clause(body))
                .or_else(|| nested_for_of_awaits_in_switch_clause(body))?,
        };
        for (site_index, (await_index, dependency, action)) in awaits.iter().enumerate() {
            let start = site_index
                .checked_sub(1)
                .map(|previous| awaits[previous].0 + 1)
                .unwrap_or(0);
            let final_in_clause = site_index + 1 == awaits.len();
            result.push(AsyncSwitchAwaitSlice {
                await_clause: clause_index,
                dependency: dependency.clone(),
                previous: {
                    let mut previous = entry_guard
                        .as_ref()
                        .map(|guard| guard.outer_before.clone())
                        .unwrap_or_default();
                    previous.extend_from_slice(&await_body[..start]);
                    previous
                },
                before: if site_index == 0 {
                    entry_guard
                        .as_ref()
                        .map(|guard| guard.outer_before.clone())
                        .unwrap_or_else(|| await_body[start..*await_index].to_vec())
                } else {
                    await_body[start..*await_index].to_vec()
                },
                after: final_in_clause
                    .then(|| {
                        let mut after = await_body[await_index + 1..].to_vec();
                        after.extend(outer_after.clone());
                        after
                    })
                    .unwrap_or_default(),
                action: action.clone(),
                first_in_clause: site_index == 0,
                final_in_clause,
                entry_guard: entry_guard.clone(),
            });
        }
    }
    (!result.is_empty()).then_some(result)
}

type DirectAsyncAwait = (usize, Expr, AsyncNestedAwaitAction);
type AsyncSwitchNestedAwaitShape = (
    Vec<DirectAsyncAwait>,
    Option<AsyncSwitchClauseGuard>,
    Vec<Stmt>,
    Vec<Stmt>,
);

fn nested_if_awaits_in_switch_clause(body: &[Stmt]) -> Option<AsyncSwitchNestedAwaitShape> {
    let (if_index, condition, then_block, else_block) =
        body.iter()
            .enumerate()
            .find_map(|(index, statement)| match statement.kind() {
                StmtKind::Expr(Expr {
                    kind:
                        ExprKind::If {
                            cond,
                            then_block,
                            else_block,
                        },
                    ..
                }) if first_await_in_block(std::slice::from_ref(statement)).is_some() => Some((
                    index,
                    cond.as_ref().clone(),
                    then_block.as_slice(),
                    else_block.as_deref().unwrap_or_default(),
                )),
                _ => None,
            })?;
    if body[..if_index]
        .iter()
        .chain(&body[if_index + 1..])
        .any(|statement| first_await_in_block(std::slice::from_ref(statement)).is_some())
    {
        return None;
    }
    let then_awaits = direct_awaits_in_block(then_block)?;
    let else_awaits = direct_awaits_in_block(else_block)?;
    let (selected, bypass, schedule_when_true, awaits) =
        match (then_awaits.is_empty(), else_awaits.is_empty()) {
            (false, true) => (then_block, else_block, true, then_awaits),
            (true, false) => (else_block, then_block, false, else_awaits),
            (false, false)
                if then_awaits.len() == 1
                    && else_awaits.len() == 1
                    && then_awaits[0].0 == 0
                    && else_awaits[0].0 == 0
                    && then_block.len() == 1
                    && else_block.len() == 1
                    && matches!(then_awaits[0].2, AsyncNestedAwaitAction::Discard)
                    && matches!(else_awaits[0].2, AsyncNestedAwaitAction::Discard) =>
            {
                let dependency = Expr::synthetic(ExprKind::Ternary {
                    cond: Box::new(condition.clone()),
                    then_expr: Box::new(then_awaits[0].1.clone()),
                    else_expr: Box::new(else_awaits[0].1.clone()),
                });
                let guard = AsyncSwitchClauseGuard {
                    condition: Expr::synthetic(ExprKind::BoolLit(true)),
                    schedule_when_true: true,
                    outer_before: body[..if_index].to_vec(),
                    selected_before: Vec::new(),
                    bypass: body[if_index + 1..].to_vec(),
                    repeat: false,
                    enter_before_condition: false,
                    repeat_update: None,
                    for_of: None,
                };
                return Some((
                    vec![(0, dependency, AsyncNestedAwaitAction::Discard)],
                    Some(guard),
                    then_block.to_vec(),
                    body[if_index + 1..].to_vec(),
                ));
            }
            _ => return None,
        };
    let first_await = awaits.first()?.0;
    let mut bypass_statements = bypass.to_vec();
    bypass_statements.extend_from_slice(&body[if_index + 1..]);
    let guard = AsyncSwitchClauseGuard {
        condition,
        schedule_when_true,
        outer_before: body[..if_index].to_vec(),
        selected_before: selected[..first_await].to_vec(),
        bypass: bypass_statements,
        repeat: false,
        enter_before_condition: false,
        repeat_update: None,
        for_of: None,
    };
    Some((
        awaits,
        Some(guard),
        selected.to_vec(),
        body[if_index + 1..].to_vec(),
    ))
}

fn nested_while_awaits_in_switch_clause(body: &[Stmt]) -> Option<AsyncSwitchNestedAwaitShape> {
    let (loop_index, condition, loop_body) =
        body.iter()
            .enumerate()
            .find_map(|(index, statement)| match statement.kind() {
                StmtKind::While {
                    cond,
                    body: loop_body,
                } if first_await_in_block(loop_body).is_some() => {
                    Some((index, cond.clone(), loop_body.as_slice()))
                }
                _ => None,
            })?;
    if body[..loop_index]
        .iter()
        .chain(&body[loop_index + 1..])
        .any(|statement| first_await_in_block(std::slice::from_ref(statement)).is_some())
    {
        return None;
    }
    let awaits = direct_awaits_in_block(loop_body)?
        .into_iter()
        .collect::<Vec<_>>();
    let first_await = awaits.first()?.0;
    let guard = AsyncSwitchClauseGuard {
        condition,
        schedule_when_true: true,
        outer_before: body[..loop_index].to_vec(),
        selected_before: loop_body[..first_await].to_vec(),
        bypass: body[loop_index + 1..].to_vec(),
        repeat: true,
        enter_before_condition: false,
        repeat_update: None,
        for_of: None,
    };
    Some((awaits, Some(guard), loop_body.to_vec(), Vec::new()))
}

fn nested_do_while_awaits_in_switch_clause(body: &[Stmt]) -> Option<AsyncSwitchNestedAwaitShape> {
    let (loop_index, loop_body, condition) =
        body.iter()
            .enumerate()
            .find_map(|(index, statement)| match statement.kind() {
                StmtKind::DoWhile {
                    body: loop_body,
                    cond,
                } if first_await_in_block(loop_body).is_some() => {
                    Some((index, loop_body.as_slice(), cond.clone()))
                }
                _ => None,
            })?;
    if body[..loop_index]
        .iter()
        .chain(&body[loop_index + 1..])
        .any(|statement| first_await_in_block(std::slice::from_ref(statement)).is_some())
    {
        return None;
    }
    let awaits = direct_awaits_in_block(loop_body)?
        .into_iter()
        .collect::<Vec<_>>();
    let first_await = awaits.first()?.0;
    let guard = AsyncSwitchClauseGuard {
        condition,
        schedule_when_true: true,
        outer_before: body[..loop_index].to_vec(),
        selected_before: loop_body[..first_await].to_vec(),
        bypass: body[loop_index + 1..].to_vec(),
        repeat: true,
        enter_before_condition: true,
        repeat_update: None,
        for_of: None,
    };
    Some((awaits, Some(guard), loop_body.to_vec(), Vec::new()))
}

fn nested_for_awaits_in_switch_clause(body: &[Stmt]) -> Option<AsyncSwitchNestedAwaitShape> {
    let (loop_index, init, condition, update, loop_body) =
        body.iter()
            .enumerate()
            .find_map(|(index, statement)| match statement.kind() {
                StmtKind::For {
                    init,
                    cond,
                    update,
                    body: loop_body,
                } if first_await_in_block(loop_body).is_some() => Some((
                    index,
                    init.as_ref().clone(),
                    cond.clone(),
                    update.as_ref().clone(),
                    loop_body.as_slice(),
                )),
                _ => None,
            })?;
    if first_await_in_block(std::slice::from_ref(&init)).is_some()
        || first_await_expression(&condition).is_some()
        || first_await_in_block(std::slice::from_ref(&update)).is_some()
        || body[..loop_index]
            .iter()
            .chain(&body[loop_index + 1..])
            .any(|statement| first_await_in_block(std::slice::from_ref(statement)).is_some())
    {
        return None;
    }
    let awaits = direct_awaits_in_block(loop_body)?
        .into_iter()
        .collect::<Vec<_>>();
    let first_await = awaits.first()?.0;
    let mut outer_before = body[..loop_index].to_vec();
    outer_before.push(init);
    let guard = AsyncSwitchClauseGuard {
        condition,
        schedule_when_true: true,
        outer_before,
        selected_before: loop_body[..first_await].to_vec(),
        bypass: body[loop_index + 1..].to_vec(),
        repeat: true,
        enter_before_condition: false,
        repeat_update: Some(Box::new(update)),
        for_of: None,
    };
    Some((awaits, Some(guard), loop_body.to_vec(), Vec::new()))
}

fn nested_for_of_awaits_in_switch_clause(body: &[Stmt]) -> Option<AsyncSwitchNestedAwaitShape> {
    let (loop_index, name, iterable, loop_body) =
        body.iter()
            .enumerate()
            .find_map(|(index, statement)| match statement.kind() {
                StmtKind::ForOf {
                    name,
                    iterable,
                    body: loop_body,
                    ..
                } if first_await_expression(iterable).is_none()
                    && matches!(iterable.kind(), ExprKind::Ident(_))
                    && first_await_in_block(loop_body).is_some() =>
                {
                    Some((index, name.clone(), iterable.clone(), loop_body.as_slice()))
                }
                _ => None,
            })?;
    if body[..loop_index]
        .iter()
        .chain(&body[loop_index + 1..])
        .any(|statement| first_await_in_block(std::slice::from_ref(statement)).is_some())
    {
        return None;
    }
    let awaits = direct_awaits_in_block(loop_body)?
        .into_iter()
        .collect::<Vec<_>>();
    let first_await = awaits.first()?.0;
    let guard = AsyncSwitchClauseGuard {
        condition: Expr::synthetic(ExprKind::BoolLit(true)),
        schedule_when_true: true,
        outer_before: body[..loop_index].to_vec(),
        selected_before: loop_body[..first_await].to_vec(),
        bypass: body[loop_index + 1..].to_vec(),
        repeat: true,
        enter_before_condition: false,
        repeat_update: None,
        for_of: Some(AsyncSwitchClauseForOf { name, iterable }),
    };
    Some((awaits, Some(guard), loop_body.to_vec(), Vec::new()))
}

fn block_contains_simple_async_await(body: &[Stmt]) -> bool {
    body.iter()
        .any(|statement| first_await_in_simple_async_statement(statement).is_some())
}

/// A loop condition that contains a suspension, together with the span of the
/// `await` inside it and the type it settles with. The whole condition is emitted
/// again after every resumption, reading the payload from a slot keyed by `span`.
#[derive(Clone)]
struct AsyncConditionExpr {
    expression: Expr,
    span: tyrus_core::span::Span,
    payload: Type,
    guard: Option<Expr>,
}

#[derive(Clone)]
enum AsyncNestedAwaitAction {
    Discard,
    Binding { name: String, ty: Type },
    Assignment { name: String },
}

#[derive(Clone)]
enum AsyncSwitchContext {
    Recursive {
        contexts: Vec<AsyncControlContext>,
        enter_depth: usize,
        exit_depth: usize,
    },
    If {
        cond: Expr,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        other: Vec<Stmt>,
        switch_in_then: bool,
    },
    While {
        cond: Expr,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
    },
    DoWhile {
        cond: Expr,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
    },
    For {
        init: Box<Stmt>,
        cond: Expr,
        update: Box<Stmt>,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
    },
    ForOf {
        name: String,
        iterable: Expr,
        element_type: Type,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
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

/// The shape of a suspension, for internal diagnostics.
fn async_await_kind_name(kind: &AsyncAwaitKind) -> &'static str {
    match kind {
        AsyncAwaitKind::Direct { .. } => "await",
        AsyncAwaitKind::Binding { .. } => "await binding",
        AsyncAwaitKind::Assignment { .. } => "await assignment",
        AsyncAwaitKind::IfCondition { .. } => "if condition",
        AsyncAwaitKind::WhileCondition { .. } => "while condition",
        AsyncAwaitKind::WhileBody { .. } => "while body",
        AsyncAwaitKind::DoWhileCondition { .. } => "do-while condition",
        AsyncAwaitKind::DoWhileBody { .. } => "do-while body",
        AsyncAwaitKind::ForCondition { .. } => "for condition",
        AsyncAwaitKind::ForBody { .. } => "for body",
        AsyncAwaitKind::ForOfBody { .. } => "for-of body",
        AsyncAwaitKind::ControlFlow { .. } => "nested control flow",
        AsyncAwaitKind::IfBranch { .. } => "if branch",
        AsyncAwaitKind::IfBothBranches { .. } => "if branches",
        AsyncAwaitKind::SwitchSubject { .. } => "switch subject",
        AsyncAwaitKind::SwitchCaseExpression { .. } => "switch case expression",
        AsyncAwaitKind::Switch { .. } => "switch body",
        AsyncAwaitKind::Expression { .. } => "await expression",
        AsyncAwaitKind::Try { .. } => "try body",
        AsyncAwaitKind::FinallyCompletion { .. } => "finally completion",
    }
}

fn conditional_guard_for_await(expression: &Expr, target: Span) -> Option<AsyncExpressionGuard> {
    match expression.kind() {
        ExprKind::BinOp { op, left, right }
            if expression_contains_await_span(right, target)
                && !expression_contains_await_span(left, target) =>
        {
            match op {
                BinOp::And => Some(AsyncExpressionGuard {
                    condition: left.as_ref().clone(),
                    kind: AsyncExpressionGuardKind::Boolean {
                        schedule_when_true: true,
                    },
                }),
                BinOp::Or => Some(AsyncExpressionGuard {
                    condition: left.as_ref().clone(),
                    kind: AsyncExpressionGuardKind::Boolean {
                        schedule_when_true: false,
                    },
                }),
                BinOp::NullCoalesce => Some(AsyncExpressionGuard {
                    condition: left.as_ref().clone(),
                    kind: AsyncExpressionGuardKind::Optional {
                        schedule_when_null: true,
                    },
                }),
                _ => conditional_guard_for_await(right, target),
            }
        }
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } if expression_contains_await_span(then_expr, target) => Some(AsyncExpressionGuard {
            condition: cond.as_ref().clone(),
            kind: AsyncExpressionGuardKind::Boolean {
                schedule_when_true: true,
            },
        }),
        ExprKind::Ternary {
            cond, else_expr, ..
        } if expression_contains_await_span(else_expr, target) => Some(AsyncExpressionGuard {
            condition: cond.as_ref().clone(),
            kind: AsyncExpressionGuardKind::Boolean {
                schedule_when_true: false,
            },
        }),
        ExprKind::OptionalMethodCall { object, args, .. }
            if !expression_contains_await_span(object, target)
                && args
                    .iter()
                    .any(|argument| expression_contains_await_span(argument, target)) =>
        {
            Some(AsyncExpressionGuard {
                condition: object.as_ref().clone(),
                kind: AsyncExpressionGuardKind::Optional {
                    schedule_when_null: false,
                },
            })
        }
        _ => async_expression_children(expression)
            .into_iter()
            .find(|child| expression_contains_await_span(child, target))
            .and_then(|child| conditional_guard_for_await(child, target)),
    }
}

#[derive(Clone)]
#[allow(
    clippy::large_enum_variant,
    reason = "boxing async suspension metadata would add allocations throughout code generation"
)]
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
    IfCondition {
        then_block: Vec<Stmt>,
        else_block: Vec<Stmt>,
        /// A larger condition with its `await` replaced by the resumed payload.
        /// `None` when the condition itself is the direct `await`.
        condition: Option<AsyncConditionExpr>,
    },
    WhileCondition {
        body: Vec<Stmt>,
        /// The condition, when the `await` is nested inside it (`while ((await
        /// next()) < limit)`). It is re-evaluated on every resumption with the
        /// suspension replaced by the payload it settled with. `None` when the
        /// condition *is* the `await`, and the payload is the condition itself.
        condition: Option<AsyncConditionExpr>,
    },
    WhileBody {
        cond: Expr,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        action: AsyncNestedAwaitAction,
        first_in_body: bool,
        final_in_body: bool,
    },
    DoWhileCondition {
        body: Vec<Stmt>,
        condition: Option<AsyncConditionExpr>,
    },
    DoWhileBody {
        cond: Expr,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        action: AsyncNestedAwaitAction,
        first_in_body: bool,
        final_in_body: bool,
    },
    ForCondition {
        init: Box<Stmt>,
        update: Box<Stmt>,
        body: Vec<Stmt>,
        condition: Option<AsyncConditionExpr>,
    },
    ForBody {
        init: Box<Stmt>,
        cond: Expr,
        update: Box<Stmt>,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        action: AsyncNestedAwaitAction,
        first_in_body: bool,
        final_in_body: bool,
    },
    ForOfBody {
        name: String,
        iterable: Expr,
        element_type: Type,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        action: AsyncNestedAwaitAction,
        first_in_body: bool,
        final_in_body: bool,
    },
    ControlFlow {
        contexts: Vec<AsyncControlContext>,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        action: AsyncNestedAwaitAction,
        enter_depth: usize,
        exit_depth: usize,
    },
    IfBranch {
        cond: Expr,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        other: Vec<Stmt>,
        await_in_then: bool,
        action: AsyncNestedAwaitAction,
        first_in_branch: bool,
        final_in_branch: bool,
        /// When the `if` is the suspending construct inside a `try` body, its
        /// suspension must route a rejection to the local `catch` rather than
        /// propagate to the caller, and run the `finally` once the branch joins.
        /// `None` for a plain top-level `if`.
        try_context: Option<AsyncTryContext>,
        control_context: Option<AsyncControlContext>,
    },
    /// One continuation state in an `if` where both branches suspend. The first
    /// state dispatches the condition once; every state then advances only its
    /// selected branch until both paths converge at the shared join.
    IfBothBranches {
        contexts: Vec<AsyncControlContext>,
        enter_depth: usize,
        exit_depth: usize,
        if_id: Span,
        cond: Expr,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        action: AsyncNestedAwaitAction,
        in_then: bool,
        first_in_if: bool,
        first_in_branch: bool,
        final_in_branch: bool,
        try_context: Option<AsyncTryContext>,
    },
    SwitchSubject {
        switch_id: Span,
        cases: Vec<SwitchCase>,
        default: Option<Vec<Stmt>>,
        default_index: Option<usize>,
        subject_type: Type,
        subject_storage: Option<String>,
        context: Option<AsyncSwitchContext>,
    },
    SwitchCaseExpression {
        switch_id: Span,
        expr: Expr,
        cases: Vec<SwitchCase>,
        default: Option<Vec<Stmt>>,
        default_index: Option<usize>,
        subject_type: Type,
        subject_storage: String,
        case_index: usize,
        span: Span,
        payload_type: Type,
        prefixes: Vec<(Expr, Type)>,
        guard: Option<AsyncExpressionGuard>,
        final_in_case_expression: bool,
        first_in_switch: bool,
        context: Option<AsyncSwitchContext>,
    },
    Switch {
        switch_id: Span,
        expr: Expr,
        cases: Vec<SwitchCase>,
        default: Option<Vec<Stmt>>,
        default_index: Option<usize>,
        await_clause: usize,
        previous: Vec<Stmt>,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        action: AsyncNestedAwaitAction,
        first_in_clause: bool,
        final_in_clause: bool,
        first_in_switch: bool,
        final_in_switch: bool,
        entry_guard: Option<AsyncSwitchClauseGuard>,
        context: Option<AsyncSwitchContext>,
    },
    Expression {
        statement: Stmt,
        span: Span,
        ty: Type,
        prefixes: Vec<(Expr, Type)>,
        guard: Option<AsyncExpressionGuard>,
        final_in_statement: bool,
    },
    Try {
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        catch_binding: String,
        catch_type: Type,
        catch_body: Vec<Stmt>,
        finally_body: Vec<Stmt>,
        action: AsyncNestedAwaitAction,
        final_in_try: bool,
    },
    FinallyCompletion {
        contexts: Vec<AsyncControlContext>,
        enter_depth: usize,
        exit_depth: usize,
        try_body: Vec<Stmt>,
        catch_binding: String,
        catch_type: Type,
        catch_body: Vec<Stmt>,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        action: AsyncNestedAwaitAction,
        mode_storage: String,
        throw_storage: String,
        return_storage: Option<String>,
        first_in_finally: bool,
        final_in_finally: bool,
    },
}

/// The `catch`/`finally` a suspending `if` inside a `try` body resumes into. It
/// mirrors the fields `AsyncAwaitKind::Try` carries so the same recovery path can
/// bind the error, run the catch body and run the finally exactly once.
#[derive(Clone)]
struct AsyncTryContext {
    catch_binding: String,
    catch_type: Type,
    catch_body: Vec<Stmt>,
    finally_body: Vec<Stmt>,
}

#[derive(Clone, PartialEq)]
enum AsyncControlContext {
    Block {
        before: Vec<Stmt>,
        after: Vec<Stmt>,
    },
    If {
        condition: Expr,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        other: Vec<Stmt>,
        selected_in_then: bool,
    },
    While {
        condition: Expr,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
    },
    DoWhile {
        condition: Expr,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
    },
    For {
        init: Box<Stmt>,
        condition: Expr,
        update: Box<Stmt>,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
    },
    ForOf {
        name: String,
        iterable: Expr,
        element_type: Type,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
    },
    Try {
        try_id: Span,
        catch_binding: String,
        catch_type: Type,
        catch_body: Vec<Stmt>,
        finally_body: Vec<Stmt>,
        before: Vec<Stmt>,
        after: Vec<Stmt>,
    },
}

fn control_flow_contexts(site: &AsyncAwaitSite) -> Option<&[AsyncControlContext]> {
    match &site.kind {
        AsyncAwaitKind::ControlFlow { contexts, .. }
        | AsyncAwaitKind::IfBothBranches { contexts, .. }
        | AsyncAwaitKind::FinallyCompletion { contexts, .. } => Some(contexts),
        AsyncAwaitKind::SwitchSubject {
            context: Some(AsyncSwitchContext::Recursive { contexts, .. }),
            ..
        }
        | AsyncAwaitKind::SwitchCaseExpression {
            context: Some(AsyncSwitchContext::Recursive { contexts, .. }),
            ..
        }
        | AsyncAwaitKind::Switch {
            context: Some(AsyncSwitchContext::Recursive { contexts, .. }),
            ..
        } => Some(contexts),
        _ => None,
    }
}

fn control_flow_contexts_mut(
    site: &mut AsyncAwaitSite,
) -> Option<(&[AsyncControlContext], &mut usize, &mut usize)> {
    match &mut site.kind {
        AsyncAwaitKind::ControlFlow {
            contexts,
            enter_depth,
            exit_depth,
            ..
        }
        | AsyncAwaitKind::IfBothBranches {
            contexts,
            enter_depth,
            exit_depth,
            ..
        }
        | AsyncAwaitKind::FinallyCompletion {
            contexts,
            enter_depth,
            exit_depth,
            ..
        } => Some((contexts, enter_depth, exit_depth)),
        AsyncAwaitKind::SwitchSubject {
            context:
                Some(AsyncSwitchContext::Recursive {
                    contexts,
                    enter_depth,
                    exit_depth,
                }),
            ..
        }
        | AsyncAwaitKind::SwitchCaseExpression {
            context:
                Some(AsyncSwitchContext::Recursive {
                    contexts,
                    enter_depth,
                    exit_depth,
                }),
            ..
        }
        | AsyncAwaitKind::Switch {
            context:
                Some(AsyncSwitchContext::Recursive {
                    contexts,
                    enter_depth,
                    exit_depth,
                }),
            ..
        } => Some((contexts, enter_depth, exit_depth)),
        _ => None,
    }
}

fn common_control_context_prefix(
    left: &[AsyncControlContext],
    right: &[AsyncControlContext],
) -> usize {
    left.iter()
        .zip(right)
        .take_while(|(left, right)| left == right)
        .count()
}

impl AsyncControlContext {
    fn with_surrounding(self, before: Vec<Stmt>, after: Vec<Stmt>) -> Self {
        match self {
            Self::Block { .. } => Self::Block { before, after },
            Self::If {
                condition,
                other,
                selected_in_then,
                ..
            } => Self::If {
                condition,
                before,
                after,
                other,
                selected_in_then,
            },
            Self::While { condition, .. } => Self::While {
                condition,
                before,
                after,
            },
            Self::DoWhile { condition, .. } => Self::DoWhile {
                condition,
                before,
                after,
            },
            Self::For {
                init,
                condition,
                update,
                ..
            } => Self::For {
                init,
                condition,
                update,
                before,
                after,
            },
            Self::ForOf {
                name,
                iterable,
                element_type,
                ..
            } => Self::ForOf {
                name,
                iterable,
                element_type,
                before,
                after,
            },
            Self::Try {
                try_id,
                catch_binding,
                catch_type,
                catch_body,
                finally_body,
                ..
            } => Self::Try {
                try_id,
                catch_binding,
                catch_type,
                catch_body,
                finally_body,
                before,
                after,
            },
        }
    }
}

#[derive(Clone)]
struct AsyncExpressionGuard {
    condition: Expr,
    kind: AsyncExpressionGuardKind,
}

#[derive(Clone)]
enum AsyncExpressionGuardKind {
    Boolean { schedule_when_true: bool },
    Optional { schedule_when_null: bool },
}

#[derive(Clone)]
struct AsyncFrameParam {
    storage_name: String,
    ty: Type,
    pattern: ParamPattern,
}

/// What an async `catch` binding has to release when its scope ends. The cases
/// release through different mechanisms, so the value says which one it is
/// rather than pairing a pointer with a flag that reinterprets it.
enum AsyncErrorCleanup<'ctx> {
    /// The caught message, cloned into the frame. Released through its own
    /// ownership bit.
    Message(StructValue<'ctx>),
    /// A `NetError`: its stable code and its message, both cloned into the
    /// frame and both released through their own ownership bits.
    NetError {
        code: StructValue<'ctx>,
        message: StructValue<'ctx>,
    },
    /// An aggregate error, owned by the runtime that built it.
    Aggregate(PointerValue<'ctx>),
}

enum AsyncSegmentFlow {
    SkipRest,
    Proceed,
}

#[derive(Default)]
struct AsyncBlockRegistry<'ctx> {
    loop_blocks: HashMap<usize, (BasicBlock<'ctx>, BasicBlock<'ctx>, BasicBlock<'ctx>)>,
    for_blocks: HashMap<
        usize,
        (
            BasicBlock<'ctx>,
            BasicBlock<'ctx>,
            BasicBlock<'ctx>,
            BasicBlock<'ctx>,
        ),
    >,
    if_blocks: HashMap<usize, BasicBlock<'ctx>>,
    if_branch_path_blocks: HashMap<Span, BasicBlock<'ctx>>,
    control_body_blocks: HashMap<
        usize,
        (
            BasicBlock<'ctx>,
            BasicBlock<'ctx>,
            BasicBlock<'ctx>,
            BasicBlock<'ctx>,
        ),
    >,
    recursive_control_blocks: HashMap<(usize, usize), AsyncRecursiveControlBlocks<'ctx>>,
    recursive_try_blocks: HashMap<Span, BasicBlock<'ctx>>,
    finally_completion_blocks: HashMap<String, AsyncFinallyCompletionBlocks<'ctx>>,
    while_body_blocks: HashMap<usize, (BasicBlock<'ctx>, BasicBlock<'ctx>)>,
    do_while_body_blocks: HashMap<usize, (BasicBlock<'ctx>, BasicBlock<'ctx>, BasicBlock<'ctx>)>,
    for_body_blocks: HashMap<
        usize,
        (
            BasicBlock<'ctx>,
            BasicBlock<'ctx>,
            BasicBlock<'ctx>,
            BasicBlock<'ctx>,
        ),
    >,
    expression_guard_blocks: HashMap<usize, BasicBlock<'ctx>>,
    for_of_blocks: HashMap<usize, (BasicBlock<'ctx>, BasicBlock<'ctx>, BasicBlock<'ctx>)>,
    try_blocks: HashMap<usize, BasicBlock<'ctx>>,
    switch_blocks: HashMap<Span, AsyncSwitchBlocks<'ctx>>,
    switch_context_blocks: HashMap<Span, AsyncSwitchContextBlocks<'ctx>>,
    switch_clause_loop_blocks: HashMap<(Span, usize), (BasicBlock<'ctx>, BasicBlock<'ctx>)>,
}

#[derive(Clone, Copy)]
enum AsyncRecursiveControlBlocks<'ctx> {
    Block,
    If {
        join: BasicBlock<'ctx>,
    },
    Try {
        join: BasicBlock<'ctx>,
    },
    Loop {
        body: BasicBlock<'ctx>,
        continue_target: BasicBlock<'ctx>,
        condition: BasicBlock<'ctx>,
        after: BasicBlock<'ctx>,
        finally_depth: usize,
    },
}

#[derive(Clone, Copy)]
struct AsyncFinallyCompletionBlocks<'ctx> {
    entry: BasicBlock<'ctx>,
    normal: BasicBlock<'ctx>,
    break_target: Option<BasicBlock<'ctx>>,
    continue_target: Option<BasicBlock<'ctx>>,
}

#[derive(Clone)]
struct AsyncSwitchBlocks<'ctx> {
    end: BasicBlock<'ctx>,
    case_blocks: Vec<BasicBlock<'ctx>>,
    unmatched: BasicBlock<'ctx>,
    clause_fallthrough: Vec<BasicBlock<'ctx>>,
}

#[derive(Clone, Copy)]
enum AsyncSwitchContextBlocks<'ctx> {
    Recursive,
    If {
        join: BasicBlock<'ctx>,
    },
    While {
        condition: BasicBlock<'ctx>,
        after: BasicBlock<'ctx>,
    },
    DoWhile {
        condition: BasicBlock<'ctx>,
        body: BasicBlock<'ctx>,
        after: BasicBlock<'ctx>,
    },
    For {
        condition: BasicBlock<'ctx>,
        update: BasicBlock<'ctx>,
        after: BasicBlock<'ctx>,
    },
    ForOf {
        condition: BasicBlock<'ctx>,
        update: BasicBlock<'ctx>,
        after: BasicBlock<'ctx>,
        index: PointerValue<'ctx>,
    },
    Try {
        join: BasicBlock<'ctx>,
    },
}

#[derive(Clone)]
struct AsyncAwaitSite {
    outer_index: usize,
    dependency: Expr,
    kind: AsyncAwaitKind,
}

#[derive(Clone)]
struct AsyncCatchAwaitSite {
    dependency: Expr,
    before: Vec<Stmt>,
    after: Vec<Stmt>,
    action: AsyncNestedAwaitAction,
    final_in_catch: bool,
}

#[derive(Clone)]
/// The jump target installed for the synchronous stretch of a suspending
/// `try`, and what the catch block needs to read the thrown value back.
struct AsyncSynchronousCatch<'ctx> {
    catch_top: PointerValue<'ctx>,
    previous: PointerValue<'ctx>,
    error_slot: PointerValue<'ctx>,
    /// The byte the thrower sets to say whether the caught value owns its
    /// buffer. A catch site can be reached by several throws, not all of them
    /// owned, so whether to release is a runtime question.
    owned_slot: PointerValue<'ctx>,
    catch_block: BasicBlock<'ctx>,
}

struct AsyncCatchAwaitGroup {
    outer_index: usize,
    recursive_try_depth: Option<usize>,
    recursive_try_id: Option<Span>,
    catch_binding: String,
    catch_type: Type,
    storage_name: String,
    finally_body: Vec<Stmt>,
    /// A suspending `if` inside `try` emits its synchronous `finally` in the
    /// shared join block. Successful catch resumption branches there directly;
    /// rejection from the catch still runs `finally` before propagation.
    finally_at_recovered: bool,
    sites: Vec<AsyncCatchAwaitSite>,
}

#[derive(Clone)]
struct AsyncFinallyAwaitSite {
    dependency: Expr,
    before: Vec<Stmt>,
    after: Vec<Stmt>,
    action: AsyncNestedAwaitAction,
    final_in_finally: bool,
}

#[derive(Clone)]
struct AsyncFinallyAwaitGroup {
    outer_index: usize,
    recursive_try_id: Option<Span>,
    mode_storage: String,
    failure_storage: String,
    completion: Option<AsyncFinallyCompletionStorage>,
    sites: Vec<AsyncFinallyAwaitSite>,
}

#[derive(Clone)]
struct AsyncFinallyCompletionStorage {
    mode_storage: String,
    throw_storage: String,
    return_storage: String,
}

fn async_promise_handle(ty: &Type) -> bool {
    matches!(transparent_codegen_type(ty), Type::Apply { name, args } if name == "Promise" && args.len() == 1)
}

fn async_http_reply_handle(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::Apply { name, args } if name == "HttpReply" && args.len() == 1
    )
}

fn async_optional_copy(ty: &Type) -> bool {
    matches!(transparent_codegen_type(ty), Type::Optional(inner) if inner.is_copy())
}

/// A handle whose bytes in a slot are the whole of it: there is no reference
/// count to raise, so copying the pointer makes a second *owner* rather than a
/// second reference.
///
/// `emit_async_clone_value_into` hands `HttpServer`, `Semaphore`, `Mutex<T>`
/// and the other counted handles a reference of their own on the way into a
/// frame slot, which is what lets the source keep its own release. These get no
/// such reference: the destination name and the source name are two names for
/// one allocation, and exactly one of them may release it.
pub(super) fn async_move_only_native_handle(ty: &Type) -> bool {
    match transparent_codegen_type(ty) {
        // `HttpServer` and `Semaphore` are the two opaque handles with a retain
        // arm in `emit_async_clone_value_into`; the rest reach its plain-store
        // arm for opaque handles.
        Type::Named(name) => {
            tyrus_core::native_handles::is_opaque_handle_name(name)
                && !matches!(name.as_str(), "HttpServer" | "Semaphore")
        }
        // The guards are unique, move-only resources, and their clone arms say
        // so in as many words.
        Type::Apply { name, args } => {
            matches!(name.as_str(), "MutexGuard" | "RwReadGuard" | "RwWriteGuard")
                && args.len() == 1
        }
        _ => false,
    }
}

fn async_ref_counted_native_handle(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::Apply { name, args }
            if matches!(name.as_str(), "Sender" | "Receiver" | "Mutex" | "RwLock")
                && args.len() == 1
    ) || matches!(transparent_codegen_type(ty), Type::Named(name) if matches!(name.as_str(), "Semaphore" | "ChildProcess"))
}

/// Which shapes the frame will ask `async_owned_value_supported` about.
///
/// This used to be a two-name list, `Named | Object`, while the predicate it
/// gates already answered for `Result`, `Union` and `Tuple` as well. So a
/// `Type.fromJson(...)` read into a local could not cross an `await` at all:
/// decoding a document and then waiting on anything did not compile, though
/// every piece needed to store it existed. The clone and the drop walkers both
/// dispatch these three explicitly; only the question was not being asked.
fn async_frame_ownable_shape(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Named(_) | Type::Object(_) | Type::Result { .. } | Type::Union(_) | Type::Tuple(_)
    )
}

fn async_copy_array(ty: &Type) -> bool {
    matches!(transparent_codegen_type(ty), Type::Array(element) if element.is_copy())
}

fn async_string_array(ty: &Type) -> bool {
    matches!(transparent_codegen_type(ty), Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str))
}

/// Serializes the redirection below. File descriptor 1 belongs to the whole
/// process, so two threads capturing at once interleave their `dup2` calls: the
/// second one points fd 1 at its own pipe, and when it restores the descriptor
/// the first capture is left reading a pipe nothing ever wrote to.
///
/// The lock lives next to the mechanism rather than at the call sites. It used
/// to live only in the REPL's test helper, which meant the guarantee held for
/// as long as every caller remembered to ask for it — and a caller that forgot
/// did not fail loudly, it produced a test that passes alone and fails under a
/// parallel run, with output belonging to some other test mixed into its own.
static STDOUT_CAPTURE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Run the closure while redirecting the process stdout to a pipe, then return
/// everything the closure wrote to stdout. `run` is invoked once inside the
/// redirected region; the closure must return normally.
///
/// # Concurrency
///
/// This replaces file descriptor 1 for the **whole process**, so anything else
/// writing to stdout while it runs has its output captured here instead. Two
/// concurrent captures are serialized by the lock above; a concurrent *printer*
/// that is not capturing cannot be — the descriptor is shared state, and the
/// only defence is not printing from another thread while this runs.
pub(crate) fn capture_stdout<F: FnOnce()>(run: F) -> Result<String, String> {
    // A panic inside `run` leaves the descriptor restored by the guard below,
    // so a poisoned lock says nothing useful about this capture's own state —
    // recover it rather than propagating.
    let _serialized = STDOUT_CAPTURE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let mut fds: [i32; 2] = [-1, -1];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err("error: failed to create pipe for stdout capture".to_string());
    }
    let read_fd = fds[0];
    let write_fd = fds[1];

    let orig_stdout = unsafe { libc::dup(1) };
    if orig_stdout < 0 {
        unsafe {
            libc::close(read_fd);
            libc::close(write_fd);
        }
        return Err("error: failed to dup stdout".to_string());
    }

    // The reader runs *while* the program does, which is what keeps a pipe
    // from being a deadlock. A pipe holds about 64 KB; draining it only after
    // `run` returned meant a program printing more than that filled the buffer
    // and blocked forever on its next write, with nobody left to read — the
    // REPL hung permanently on any evaluation with enough output, and no
    // amount of waiting recovered it. Confirmed against this function before
    // the change: 128 KB never came back.
    let reader = std::thread::spawn(move || {
        // The `File` owns the descriptor and closes it when the thread ends.
        let mut pipe = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(read_fd) };
        let mut output = Vec::new();
        let _ = std::io::Read::read_to_end(&mut pipe, &mut output);
        output
    });

    // Restoring on the way out, however that happens: a panic inside `run`
    // used to leave file descriptor 1 pointing at a pipe for the rest of the
    // process, which silently swallowed everything printed afterwards.
    struct RestoreStdout(i32);
    impl Drop for RestoreStdout {
        fn drop(&mut self) {
            unsafe {
                libc::dup2(self.0, 1);
                libc::close(self.0);
            }
        }
    }

    {
        let _restore = RestoreStdout(orig_stdout);
        unsafe {
            libc::dup2(write_fd, 1);
            libc::close(write_fd);
        }

        run();

        // Into the pipe before the descriptor is switched back, or libc's own
        // buffer would be flushed to the restored stdout instead.
        unsafe { libc::fflush(std::ptr::null_mut()) };
        // `_restore` drops here, which puts the real stdout back on descriptor
        // 1. That leaves no open handle to the write end of the pipe, so the
        // reader sees end-of-file and finishes.
    }

    let output = reader
        .join()
        .map_err(|_| "error: the stdout capture reader panicked".to_string())?;

    Ok(String::from_utf8_lossy(&output).into_owned())
}

/// # What this cannot do
///
/// File descriptor 1 belongs to the process, so while a capture is in flight
/// *every* thread's stdout goes into the pipe, not only the caller's. The lock
/// above serializes captures against each other; it cannot serialize them
/// against a writer that knows nothing about it. A caller that needs its own
/// output exactly has to bracket it — see `strip_test_harness_lines` in the
/// JIT tests, which drops the test harness's progress lines for that reason.

/// The runtime helpers that compute a value from their scalar arguments and do
/// nothing else: no memory touched, no unwinding, and a return on every input.
///
/// Membership is a claim about the Rust body, so adding a name here without
/// reading it is how a miscompile gets in. The three questions are: does it
/// touch memory (including reaching `tyrus_panic`, which writes to stderr), can
/// its own arithmetic trap under a debug runtime's overflow checks, and does it
/// carry state between calls.
pub(crate) const PURE_TOTAL_RUNTIME_FNS: &[&str] = &[
    "tyrus_char_is_alphabetic",
    "tyrus_char_is_alphanumeric",
    "tyrus_char_is_digit",
    "tyrus_char_is_valid",
    "tyrus_char_is_whitespace",
    "tyrus_char_to_lower",
    "tyrus_char_to_upper",
    "tyrus_math_abs",
    "tyrus_math_acos",
    "tyrus_math_asin",
    "tyrus_math_atan",
    "tyrus_math_atan2",
    "tyrus_math_cbrt",
    "tyrus_math_ceil",
    "tyrus_math_clamp",
    "tyrus_math_clamp_max",
    "tyrus_math_clamp_min",
    "tyrus_math_clz32",
    "tyrus_math_copysign",
    "tyrus_math_cos",
    "tyrus_math_cosh",
    "tyrus_math_deg_to_rad",
    "tyrus_math_exp",
    "tyrus_math_floor",
    "tyrus_math_fmod",
    "tyrus_math_gcd",
    "tyrus_math_hypot",
    "tyrus_math_imul",
    "tyrus_math_inverse_lerp",
    "tyrus_math_lerp",
    "tyrus_math_log",
    "tyrus_math_log10",
    "tyrus_math_log2",
    "tyrus_math_log_base",
    "tyrus_math_max",
    "tyrus_math_min",
    "tyrus_math_pow",
    "tyrus_math_powi",
    "tyrus_math_rad_to_deg",
    "tyrus_math_remap",
    "tyrus_math_round",
    "tyrus_math_round_to",
    "tyrus_math_sign",
    "tyrus_math_sin",
    "tyrus_math_sinh",
    "tyrus_math_smoothstep",
    "tyrus_math_sqrt",
    "tyrus_math_tan",
    "tyrus_math_tanh",
    "tyrus_math_to_cartesian",
    "tyrus_math_to_polar",
    "tyrus_math_trunc",
];

pub(crate) fn is_pure_total_runtime_fn(name: &str) -> bool {
    PURE_TOTAL_RUNTIME_FNS.contains(&name)
}

/// The runtime helpers that read memory through their arguments, write none,
/// and return on every input.
///
/// Membership is the same kind of claim as [`PURE_TOTAL_RUNTIME_FNS`], with one
/// extra question: does the body allocate. An allocation is a write, so a
/// helper that copies its input to sort it does not belong here however
/// obviously read-only it looks from the signature — which is why `median`,
/// `mode` and `percentile` are absent (`to_vec`, `HashMap`) while `mean`,
/// `variance` and `std_dev`, which fold the slice in place, are present.
pub(crate) const READING_TOTAL_RUNTIME_FNS: &[&str] = &[
    "tyrus_math_approx_equal",
    "tyrus_math_mean",
    "tyrus_math_std_dev",
    "tyrus_math_variance",
];

pub(crate) fn is_reading_total_runtime_fn(name: &str) -> bool {
    READING_TOTAL_RUNTIME_FNS.contains(&name)
}

/// The runtime helpers that are pure in the ordinary sense but may end the
/// process instead of returning, so they get `nounwind` and nothing else.
///
/// Two reasons land a function here: an explicit `tyrus_panic` on overflow, or
/// integer arithmetic of its own that a debug runtime's overflow checks would
/// trap. Both make `willreturn` false, and both make `readnone` false too,
/// because the abort path writes a message.
pub(crate) const PURE_ABORTING_RUNTIME_FNS: &[&str] = &[
    "tyrus_math_combination",
    "tyrus_math_factorial",
    "tyrus_math_fibonacci",
    "tyrus_math_is_prime",
    "tyrus_math_lcm",
    "tyrus_math_next_prime",
    "tyrus_math_permutation",
];

pub(crate) fn is_pure_aborting_runtime_fn(name: &str) -> bool {
    PURE_ABORTING_RUNTIME_FNS.contains(&name)
}
