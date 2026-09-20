//! `process.argv` lowering.
//!
//! The arguments are produced by the runtime rather than threaded through the
//! generated `main`: the Rust standard library captures `argc`/`argv` during
//! process startup, so `main`'s signature stays unchanged.

use crate::Codegen;
use inkwell::values::BasicValueEnum;
use tyrus_core::ast::{Expr, ExprKind, Type};

impl<'ctx> Codegen<'ctx> {
    /// Whether an expression is the `process` namespace itself, and not a user
    /// binding that shadows the name.
    pub(super) fn is_process_namespace(&self, expr: &Expr) -> bool {
        matches!(expr.kind(), ExprKind::Ident(name) if name == "process")
            && self.load_var("process").is_none()
    }

    /// Emits `process.argv` as a `string[]`.
    pub(super) fn emit_process_argv(&mut self) -> Result<BasicValueEnum<'ctx>, String> {
        let array_ty = self.llvm_type(&Type::Array(Box::new(Type::Str)));
        let slot = self.builder.build_alloca(array_ty, "process.argv").unwrap();
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let argv_fn = self.declare_libc_fn("tyrus_process_argv", &[ptr_ty.into()], None);
        self.builder
            .build_call(argv_fn, &[slot.into()], "")
            .unwrap();
        let value = self
            .builder
            .build_load(array_ty, slot, "process.argv.value")
            .unwrap();
        self.record_owned_native_result(value, Type::Array(Box::new(Type::Str)));
        Ok(value)
    }

    /// Emits `process.pid` as a `u32`.
    pub(super) fn emit_process_pid(&mut self) -> Result<BasicValueEnum<'ctx>, String> {
        let pid_fn = self.declare_libc_fn(
            "tyrus_process_pid",
            &[],
            Some(self.context.i32_type().into()),
        );
        Ok(self
            .builder
            .build_call(pid_fn, &[], "process.pid")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    /// Emits `process.ppid` as a `u32`.
    pub(super) fn emit_process_ppid(&mut self) -> Result<BasicValueEnum<'ctx>, String> {
        let ppid_fn = self.declare_libc_fn(
            "tyrus_process_ppid",
            &[],
            Some(self.context.i32_type().into()),
        );
        Ok(self
            .builder
            .build_call(ppid_fn, &[], "process.ppid")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    /// Emits `process.cwd()` as an owned `string`.
    pub(super) fn emit_process_cwd(&mut self) -> Result<BasicValueEnum<'ctx>, String> {
        let cwd_fn = self.declare_libc_fn("tyrus_process_cwd", &[], Some(self.string_abi_type()));
        let result = self
            .builder
            .build_call(cwd_fn, &[], "process.cwd")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        self.record_owned_native_result(result, Type::Str);
        Ok(result)
    }

    /// Emits `process.memoryUsage()` as a `MemoryInfo`.
    pub(super) fn emit_process_memory_usage(&mut self) -> Result<BasicValueEnum<'ctx>, String> {
        let struct_ty = self.llvm_type(&Type::Named("MemoryInfo".to_string()));
        let slot = self
            .builder
            .build_alloca(struct_ty, "process.memoryUsage")
            .unwrap();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let memory_usage_fn =
            self.declare_libc_fn("tyrus_process_memory_usage", &[pointer.into()], None);
        self.builder
            .build_call(memory_usage_fn, &[slot.into()], "")
            .unwrap();
        Ok(self
            .builder
            .build_load(struct_ty, slot, "process.memoryUsage.value")
            .unwrap())
    }

    /// Emits `process.cpuUsage()` as a `CpuUsage`.
    pub(super) fn emit_process_cpu_usage(&mut self) -> Result<BasicValueEnum<'ctx>, String> {
        let struct_ty = self.llvm_type(&Type::Named("CpuUsage".to_string()));
        let slot = self
            .builder
            .build_alloca(struct_ty, "process.cpuUsage")
            .unwrap();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let cpu_usage_fn = self.declare_libc_fn("tyrus_process_cpu_usage", &[pointer.into()], None);
        self.builder
            .build_call(cpu_usage_fn, &[slot.into()], "")
            .unwrap();
        Ok(self
            .builder
            .build_load(struct_ty, slot, "process.cpuUsage.value")
            .unwrap())
    }

    /// Emits `process.uptime()` as a `u64` (milliseconds).
    pub(super) fn emit_process_uptime(&mut self) -> Result<BasicValueEnum<'ctx>, String> {
        let uptime_fn = self.declare_libc_fn(
            "tyrus_process_uptime",
            &[],
            Some(self.context.i64_type().into()),
        );
        Ok(self
            .builder
            .build_call(uptime_fn, &[], "process.uptime")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    /// Emits `exec(command, args?)` without involving a shell. An omitted
    /// argument list crosses the ABI as an empty array, not an optional box.
    pub(super) fn emit_process_exec(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let command = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
        let argument_type = Type::Array(Box::new(Type::Str));
        let arguments = match args.get(1) {
            Some(value)
                if matches!(
                    self.expr_type_hint(value).map(|ty| self.resolve_type(&ty)),
                    Some(Type::Optional(inner)) if *inner == argument_type
                ) =>
            {
                let optional = self.emit_expr(value)?.into_pointer_value();
                let function = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .ok_or("internal: process exec outside function")?;
                let absent = self
                    .context
                    .append_basic_block(function, "process.args.absent");
                let present = self
                    .context
                    .append_basic_block(function, "process.args.present");
                let merge = self
                    .context
                    .append_basic_block(function, "process.args.merge");
                let is_absent = self
                    .builder
                    .build_is_null(optional, "process.args.is_absent")
                    .map_err(|error| error.to_string())?;
                self.builder
                    .build_conditional_branch(is_absent, absent, present)
                    .map_err(|error| error.to_string())?;

                self.builder.position_at_end(absent);
                self.builder
                    .build_unconditional_branch(merge)
                    .map_err(|error| error.to_string())?;

                self.builder.position_at_end(present);
                let payload = self
                    .builder
                    .build_load(
                        self.llvm_type(&argument_type),
                        optional,
                        "process.args.payload",
                    )
                    .map_err(|error| error.to_string())?;
                let present_end = self.builder.get_insert_block().unwrap();
                self.builder
                    .build_unconditional_branch(merge)
                    .map_err(|error| error.to_string())?;

                self.builder.position_at_end(merge);
                let arguments = self
                    .builder
                    .build_phi(self.llvm_type(&argument_type), "process.args")
                    .map_err(|error| error.to_string())?;
                let empty = self.llvm_type(&argument_type).const_zero();
                arguments.add_incoming(&[(&empty, absent), (&payload, present_end)]);
                arguments.as_basic_value()
            }
            Some(value) => self.emit_expr_as(value, &argument_type)?,
            None => self.llvm_type(&argument_type).const_zero(),
        };
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let arguments_slot = self
            .builder
            .build_alloca(self.llvm_type(&argument_type), "process.args.abi")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(arguments_slot, arguments)
            .map_err(|error| error.to_string())?;
        let exec = self.declare_libc_fn(
            "tyrus_process_exec",
            &[self.string_abi_type().into(), pointer.into()],
            Some(pointer.into()),
        );
        let child = self
            .builder
            .build_call(
                exec,
                &[command.into(), arguments_slot.into()],
                "process.exec",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| "internal: process exec did not return a child handle".to_string())?;
        self.guard_process_runtime_error()?;
        let child_type = Type::Named("ChildProcess".to_string());
        self.record_owned_native_result(child, child_type);
        Ok(child)
    }

    fn guard_process_runtime_error(&mut self) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let taken_ty = self
            .context
            .struct_type(&[self.string_abi_type(), self.string_abi_type()], false);
        let taken_slot = self
            .builder
            .build_alloca(taken_ty, "process.error.taken")
            .unwrap();
        self.builder
            .build_store(taken_slot, taken_ty.const_zero())
            .unwrap();
        let take = self.declare_libc_fn("tyrus_process_take_error", &[pointer.into()], None);
        self.builder
            .build_call(take, &[taken_slot.into()], "")
            .unwrap();
        let code_field = self
            .builder
            .build_struct_gep(taken_ty, taken_slot, 0, "process.error.code_field")
            .unwrap();
        let code = self
            .builder
            .build_load(self.string_abi_type(), code_field, "process.error.code")
            .unwrap()
            .into_struct_value();
        let failed = self
            .builder
            .build_not(self.string_is_null(code)?, "process.error.present")
            .map_err(|error| error.to_string())?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "error: process call is not inside a function".to_string())?;
        let failure = self.context.append_basic_block(function, "process.error");
        let success = self.context.append_basic_block(function, "process.ok");
        self.builder
            .build_conditional_branch(failed, failure, success)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(failure);
        let message_field = self
            .builder
            .build_struct_gep(taken_ty, taken_slot, 1, "process.error.message_field")
            .unwrap();
        let message = self
            .builder
            .build_load(
                self.string_abi_type(),
                message_field,
                "process.error.message",
            )
            .unwrap();
        let error_type = Type::Named("ProcessError".to_string());
        let error = self
            .builder
            .build_insert_value(
                self.llvm_type(&error_type).into_struct_type().const_zero(),
                code,
                0,
                "process.error.value.code",
            )
            .map_err(|error| error.to_string())?;
        let error = self
            .builder
            .build_insert_value(error, message, 1, "process.error.value.message")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let async_throw = self.async_results.last().copied().map(|promise| {
            (
                promise,
                crate::AsyncRejection::Structured {
                    code_index: 0,
                    message_index: 1,
                },
            )
        });
        self.emit_recoverable_runtime_error_cleanups()?;
        self.emit_throw_value_in_async(
            error.into(),
            crate::ThrownValue::Other,
            function,
            async_throw,
            self.context.bool_type().const_zero(),
            &error_type,
        )?;
        self.builder.position_at_end(success);
        Ok(())
    }
}
