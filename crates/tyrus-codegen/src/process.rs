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
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let cwd_fn = self.declare_libc_fn("tyrus_process_cwd", &[], Some(pointer.into()));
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
}
