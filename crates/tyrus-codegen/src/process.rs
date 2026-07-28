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
}
