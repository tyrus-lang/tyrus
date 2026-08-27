//! Persistent ORC JIT session powering the REPL.
//!
//! The REPL historically recompiled and re-ran the entire session buffer on
//! every input: each evaluation wrapped the whole buffer in a fresh `main` and
//! handed it to a brand-new MCJIT execution engine, so statements that were
//! evaluated before re-executed (and re-printed) every time. The fix is a
//! persistent JIT engine (ORC v2 `LLJIT`) that lives for the whole REPL
//! session and receives one module per evaluation:
//!
//! * declarations stay at module scope, so the module-level functions and
//!   globals they produce persist in the JIT's symbol table across evaluations;
//! * the statements of each evaluation become the body of a dedicated
//!   `__repl_step_N` function that is compiled once and run once;
//! * symbols already materialized by a previous module are marked
//!   [`inkwell::module::Linkage::AvailableExternally`], so LLJIT resolves them
//!   to the existing definitions instead of failing with a duplicate symbol.
//!
//! [`ReplJitSession`] owns the `LLJIT` instance, its thread-safe context and
//! the set of symbols already registered. Every codegen run reuses the same
//! LLVM context, which is what allows later modules to reference globals
//! defined by earlier ones.

use std::collections::HashSet;
use std::ffi::CString;
use std::mem::forget;

use super::CompileTarget;
use inkwell::context::Context;
use inkwell::module::{Linkage, Module};
use llvm_sys::core::{LLVMContextCreate, LLVMContextDispose};
use llvm_sys::error::{LLVMDisposeErrorMessage, LLVMErrorRef, LLVMGetErrorMessage};
use llvm_sys::orc2::lljit::{
    LLVMOrcCreateLLJIT, LLVMOrcCreateLLJITBuilder, LLVMOrcDisposeLLJIT,
    LLVMOrcLLJITAddLLVMIRModule, LLVMOrcLLJITBuilderSetJITTargetMachineBuilder,
    LLVMOrcLLJITGetMainJITDylib, LLVMOrcLLJITLookup, LLVMOrcLLJITRef,
};
use llvm_sys::orc2::{
    LLVMOrcCreateDynamicLibrarySearchGeneratorForProcess,
    LLVMOrcCreateNewThreadSafeContextFromLLVMContext, LLVMOrcCreateNewThreadSafeModule,
    LLVMOrcDisposeThreadSafeContext, LLVMOrcJITDylibAddGenerator, LLVMOrcJITDylibRef,
    LLVMOrcJITTargetMachineBuilderDetectHost, LLVMOrcThreadSafeContextRef,
};
use llvm_sys::prelude::LLVMContextRef;
use llvm_sys::target::{
    LLVM_InitializeNativeAsmParser, LLVM_InitializeNativeAsmPrinter, LLVM_InitializeNativeTarget,
};
use tyrus_core::ast::{Item, Program, Stmt, StmtKind};

use crate::Codegen;
use crate::core::capture_stdout;

/// A persistent in-process JIT engine for a REPL session.
///
/// Each evaluation adds one module to the same `LLJIT`. Modules are keyed by
/// the symbols they define: symbols already present in the JIT are marked
/// `available_externally` so the new module references the existing
/// definitions, and only the requested step function is run.
pub struct ReplJitSession {
    /// The context every module of this session is built in, kept because
    /// LLVM 22 removed `LLVMOrcThreadSafeContextGetContext` — a thread-safe
    /// context no longer hands out the context it guards. The direction is
    /// inverted instead: the context is created first and the thread-safe
    /// wrapper is built around it, so this is the same pointer the wrapper
    /// holds rather than a second one.
    ///
    /// Ownership moved to `ts_context` at construction, so nothing here may
    /// dispose it; `Drop` disposes the wrapper, which disposes this.
    context: LLVMContextRef,
    ts_context: LLVMOrcThreadSafeContextRef,
    jit: LLVMOrcLLJITRef,
    main_dylib: LLVMOrcJITDylibRef,
    known_symbols: HashSet<String>,
    cleanup_symbols: Vec<String>,
    next_cleanup_id: usize,
}

impl ReplJitSession {
    /// Create a persistent `LLJIT` engine for the current process.
    ///
    /// The engine resolves symbols from the host process (the tyrus runtime
    /// helpers linked into the binary via `--export-dynamic`), so generated
    /// code can call `console.log`, string helpers and `tyrus_panic`.
    pub fn new() -> Result<Self, String> {
        unsafe {
            // Register the native target so the JIT can emit machine code. The
            // initializers are idempotent, so multiple sessions share one set
            // of registered targets.
            LLVM_InitializeNativeTarget();
            LLVM_InitializeNativeAsmPrinter();
            LLVM_InitializeNativeAsmParser();

            let context = LLVMContextCreate();
            if context.is_null() {
                return Err("failed to create the JIT context".to_string());
            }
            // Takes ownership of `context`: the thread-safe wrapper holds it
            // and disposes it, which is why the failure path below is the last
            // place allowed to dispose it directly.
            let ts_context = LLVMOrcCreateNewThreadSafeContextFromLLVMContext(context);
            if ts_context.is_null() {
                LLVMContextDispose(context);
                return Err("failed to create the JIT context".to_string());
            }

            let mut target_machine = std::ptr::null_mut();
            let err = LLVMOrcJITTargetMachineBuilderDetectHost(&mut target_machine);
            if !err.is_null() {
                let msg = orc_error_message(err);
                LLVMOrcDisposeThreadSafeContext(ts_context);
                return Err(format!("failed to detect the host target: {msg}"));
            }

            let builder = LLVMOrcCreateLLJITBuilder();
            LLVMOrcLLJITBuilderSetJITTargetMachineBuilder(builder, target_machine);

            let mut jit = std::ptr::null_mut();
            let err = LLVMOrcCreateLLJIT(&mut jit, builder);
            if !err.is_null() {
                let msg = orc_error_message(err);
                LLVMOrcDisposeThreadSafeContext(ts_context);
                return Err(format!("failed to create the JIT engine: {msg}"));
            }

            let main_dylib = LLVMOrcLLJITGetMainJITDylib(jit);

            let mut generator = std::ptr::null_mut();
            let err = LLVMOrcCreateDynamicLibrarySearchGeneratorForProcess(
                &mut generator,
                0,
                None,
                std::ptr::null_mut(),
            );
            if !err.is_null() {
                let msg = orc_error_message(err);
                LLVMOrcDisposeLLJIT(jit);
                LLVMOrcDisposeThreadSafeContext(ts_context);
                return Err(format!(
                    "failed to create the process symbol generator: {msg}"
                ));
            }
            LLVMOrcJITDylibAddGenerator(main_dylib, generator);

            Ok(Self {
                context,
                ts_context,
                jit,
                main_dylib,
                known_symbols: HashSet::new(),
                cleanup_symbols: Vec::new(),
                next_cleanup_id: 0,
            })
        }
    }

    /// Compile `program` into the shared context, register the module in the
    /// persistent JIT and run the `step_name` entry point, returning the
    /// captured stdout.
    ///
    /// The full accumulated program is compiled on every call (the front-end
    /// is fast); only the symbols that are new to this evaluation are
    /// materialized by the JIT, the rest are marked `available_externally`.
    pub fn add_and_run(
        &mut self,
        program: &Program,
        project_name: &str,
        step_name: &str,
    ) -> Result<String, String> {
        self.add_module(program, project_name)?;
        self.run_step(step_name)
    }

    /// Compile `program` and register it in the persistent JIT without running
    /// anything. Used for declaration-only evaluations, which must still be
    /// validated and whose symbols must be registered for later evaluations.
    pub fn add_module(&mut self, program: &Program, project_name: &str) -> Result<(), String> {
        unsafe {
            let raw_context = self.context;
            // `context` does not own `raw_context`: it is borrowed from
            // `self.ts_context`, which disposes it in `Drop for
            // ReplJitSession`. `Context::new` builds an *owning* wrapper
            // whose own Drop impl calls `LLVMContextDispose`, so it must
            // never run here — wrap it in `ManuallyDrop` immediately, before
            // any fallible call (`codegen_and_verify` below returns `Err` on
            // ordinary compiler bugs such as an IR-verification failure).
            // Without this, an early `?` return would dispose the context
            // out from under `ts_context`: a use-after-free the moment the
            // corrupted session compiles anything else, and a double free
            // when `ts_context` is later disposed for real.
            let context = std::mem::ManuallyDrop::new(Context::new(raw_context));
            let cleanup_name = format!("__tyrus_repl_cleanup_{}", self.next_cleanup_id);
            self.next_cleanup_id += 1;
            let new_globals = collect_new_globals(program, &self.known_symbols);
            let codegen = Codegen::new(&context, project_name, false, CompileTarget::Native);
            let module = codegen.codegen_and_verify_with_repl_cleanup(
                program,
                Some(&cleanup_name),
                &new_globals,
            )?;
            self.mark_known_symbols(&module);
            Codegen::<'_>::optimize_module(&module);
            let new_symbols = collect_new_symbols(&module);

            let ts_module = LLVMOrcCreateNewThreadSafeModule(module.as_mut_ptr(), self.ts_context);
            // The inkwell module wrapper must not run its Drop impl either:
            // the raw LLVM module is now owned by the ThreadSafeModule.
            forget(module);
            if ts_module.is_null() {
                return Err("failed to create the JIT module".to_string());
            }

            let err = LLVMOrcLLJITAddLLVMIRModule(self.jit, self.main_dylib, ts_module);
            if !err.is_null() {
                // Ownership of ts_module transfers to the JIT even on error.
                let msg = orc_error_message(err);
                return Err(format!("error[jit]: failed to add the module: {msg}"));
            }

            self.known_symbols.extend(new_symbols);
            self.cleanup_symbols.push(cleanup_name);
        }
        Ok(())
    }

    /// Mark every previously registered symbol in `module` as
    /// `available_externally` so the JIT resolves it to the existing
    /// definition instead of redefining it.
    fn mark_known_symbols(&self, module: &Module<'_>) {
        for function in module.get_functions() {
            if let Ok(name) = function.get_name().to_str() {
                if self.known_symbols.contains(name) {
                    function.set_linkage(Linkage::AvailableExternally);
                }
            }
        }
        for global in module.get_globals() {
            if let Ok(name) = global.get_name().to_str() {
                if self.known_symbols.contains(name) {
                    global.set_linkage(Linkage::AvailableExternally);
                }
            }
        }
    }

    fn run_step(&self, step_name: &str) -> Result<String, String> {
        let c_step =
            CString::new(step_name).map_err(|_| "error[jit]: invalid step name".to_string())?;
        let mut address: u64 = 0;
        let err = unsafe { LLVMOrcLLJITLookup(self.jit, &mut address, c_step.as_ptr()) };
        if !err.is_null() {
            let msg = orc_error_message(err);
            return Err(format!("error[jit]: step `{step_name}` not found: {msg}"));
        }
        if address == 0 {
            return Err(format!(
                "error[jit]: step `{step_name}` resolved to a null address"
            ));
        }
        capture_stdout(|| unsafe {
            let step: unsafe extern "C" fn() -> i32 = std::mem::transmute(address);
            step();
        })
    }
}

impl Drop for ReplJitSession {
    fn drop(&mut self) {
        unsafe {
            for cleanup_name in self.cleanup_symbols.iter().rev() {
                let Ok(cleanup_name) = CString::new(cleanup_name.as_str()) else {
                    continue;
                };
                let mut address: u64 = 0;
                let err = LLVMOrcLLJITLookup(self.jit, &mut address, cleanup_name.as_ptr());
                if !err.is_null() {
                    llvm_sys::error::LLVMConsumeError(err);
                    continue;
                }
                if address != 0 {
                    let cleanup: unsafe extern "C" fn() = std::mem::transmute(address);
                    cleanup();
                }
            }
            let err = LLVMOrcDisposeLLJIT(self.jit);
            if !err.is_null() {
                llvm_sys::error::LLVMConsumeError(err);
            }
            LLVMOrcDisposeThreadSafeContext(self.ts_context);
        }
    }
}

/// Return the externally visible globals introduced by this module. Globals
/// from earlier REPL modules are already present in `known_symbols` and must
/// be cleaned by their original module only.
fn collect_new_globals(program: &Program, known_symbols: &HashSet<String>) -> Vec<String> {
    program
        .items
        .iter()
        .filter_map(|item| {
            let Item::Stmt(Stmt {
                kind: StmtKind::VarDecl { name, .. },
                ..
            }) = item
            else {
                return None;
            };
            (!known_symbols.contains(name)).then(|| name.clone())
        })
        .collect()
}

/// Names of the externally visible symbols a module defines. Functions that
/// are mere declarations (host symbols such as `printf` or `tyrus_panic`) and
/// private globals (string literals, format strings) are skipped: they either
/// resolve through the process or are per-module, so they never collide.
fn collect_new_symbols(module: &Module<'_>) -> Vec<String> {
    let mut names = Vec::new();
    for function in module.get_functions() {
        if function.count_basic_blocks() == 0 {
            continue;
        }
        if let Ok(name) = function.get_name().to_str() {
            names.push(name.to_string());
        }
    }
    for global in module.get_globals() {
        if matches!(global.get_linkage(), Linkage::Internal | Linkage::Private) {
            continue;
        }
        if let Ok(name) = global.get_name().to_str() {
            names.push(name.to_string());
        }
    }
    names
}

/// Extract and own the message of an ORC error, disposing the C string.
fn orc_error_message(err: LLVMErrorRef) -> String {
    unsafe {
        let message = LLVMGetErrorMessage(err);
        let text = std::ffi::CStr::from_ptr(message)
            .to_string_lossy()
            .into_owned();
        LLVMDisposeErrorMessage(message);
        text
    }
}
