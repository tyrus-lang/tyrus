//! Codegen for the `tyrus:test` framework: `describe`/`test`/hook
//! registration, the per-closure wrapper that turns a `throw` into a
//! status + message, and the `expect` matcher chains.
//!
//! Registration hands the runtime (`crates/tyrus-runtime/src/test.rs`) a
//! wrapper/context/drop triple per closure, the same closure contract
//! `Promise.then` already uses: the context heap-holds the `{ function,
//! environment }` struct and `tyrus_drop_promise_closure_context` frees both.
//! The wrapper is a fresh function of type `i32(ptr, ptr)` (result slot, then
//! context) that installs the language's own catch context around a single
//! indirect call to the closure. A synchronous `throw` therefore unwinds
//! through `setjmp`/`longjmp` inside *generated* code and lands back in the
//! wrapper, which stores the thrown string into `TyrusTestResult.message` and
//! returns 1; an async closure returns its promise handle instead, which the
//! runtime awaits and rejects. No `longjmp` ever crosses the C boundary.
//!
//! Matcher chains are recognized in the method-call dispatch by peeling only
//! through `.not` until the receiver is `expect(actual)`. The actual value is
//! evaluated exactly once, the comparison is emitted inline, and a failed
//! assert throws a static message into the surrounding catch frame.

use super::*;
use inkwell::{FloatPredicate, IntPredicate};

/// The `.not` chain modifier; kept here so the peel and the emitted messages
/// share one spelling with the type checker.
const NOT_MATCHER: &str = "not";

impl<'ctx> Codegen<'ctx> {
    /// Handles `describe`/`test`/`it`/hooks/`expect` from the function-call
    /// dispatch. Returns `Ok(None)` when `callee` is not a test target so the
    /// normal call handling proceeds.
    pub(super) fn emit_test_fn_call(
        &mut self,
        callee: &str,
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        use tyrus_core::test::*;
        match callee {
            DESCRIBE_TARGET => self.emit_test_describe(args).map(Some),
            EXPECT_TARGET => self.emit_test_expect(args).map(Some),
            TEST_TARGET | IT_TARGET => self.emit_test_register(Some(0), args).map(Some),
            BEFORE_ALL_TARGET => self.emit_test_register(Some(1), args).map(Some),
            AFTER_ALL_TARGET => self.emit_test_register(Some(2), args).map(Some),
            BEFORE_EACH_TARGET => self.emit_test_register(Some(3), args).map(Some),
            AFTER_EACH_TARGET => self.emit_test_register(Some(4), args).map(Some),
            _ => Ok(None),
        }
    }

    /// `describe(name, callback)`: run the callback synchronously so the
    /// `test`/hook registrations it performs land in the opened suite frame.
    fn emit_test_describe(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `describe` expects 2 arguments, found {}",
                args.len()
            ));
        }
        self.emit_test_registration("tyrus_test_describe", None, Some(&args[0]), &args[1])
    }

    /// `expect(actual)` alone: evaluate the argument for its side effects and
    /// produce the opaque assertion value. The returned value carries the
    /// registered empty interface layout so `const a = expect(x);` can bind it;
    /// the matcher chain never reads it back (see `emit_test_method_call`).
    fn emit_test_expect(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `expect` expects 1 argument, found {}",
                args.len()
            ));
        }
        self.emit_expr(&args[0])?;
        let assertion = self.llvm_type(&Type::Named(tyrus_core::test::ASSERTION_TYPE.to_string()));
        Ok(assertion.const_zero().into())
    }

    /// `test`/`it`/`beforeAll`/`afterAll`/`beforeEach`/`afterEach` with `kind`
    /// in the runtime's 0..4 convention: `test`/`it` take `(name, callback)` —
    /// `expects` a name string — while the hooks take a bare `(callback)`.
    fn emit_test_register(
        &mut self,
        kind: Option<i32>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let kind = kind.expect("test kinds are always provided");
        let callback = if kind == 0 {
            if args.len() != 2 {
                return Err(format!(
                    "error: `test`/`it` expect 2 arguments, found {}",
                    args.len()
                ));
            }
            &args[1]
        } else {
            if args.len() != 1 {
                return Err(format!(
                    "error: test hooks expect 1 argument, found {}",
                    args.len()
                ));
            }
            &args[0]
        };
        self.emit_test_registration(
            "tyrus_test_register",
            Some(kind),
            (kind == 0).then_some(&args[0]),
            callback,
        )
    }

    /// Emit the registration call to `runtime_name`: build the closure, heap
    /// the `{ function, environment }` context, generate the wrapper function,
    /// and hand all three (plus the drop callback) to the runtime.
    fn emit_test_registration(
        &mut self,
        runtime_name: &str,
        kind: Option<i32>,
        name: Option<&Expr>,
        callback: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_ty = self.context.i32_type();
        let name_value = match name {
            Some(name) => self.emit_expr_as(name, &Type::Str)?.into_struct_value(),
            // Hooks carry no name: pass the absent `TyrusString`.
            None => self.llvm_type(&Type::Str).into_struct_type().const_zero(),
        };

        // The wrapper needs to know whether the closure returns a promise so it
        // can relay it to the result slot for the runtime to await. Only an
        // `async` arrow form is async here; a named function reference is
        // always synchronous.
        let callback_return = match callback.kind() {
            ExprKind::ArrowFn { is_async, .. } if *is_async => Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Void],
            },
            _ => Type::Void,
        };
        let callback_type = Type::Function {
            params: Vec::new(),
            ret: Box::new(callback_return.clone()),
        };
        let closure = match callback.kind() {
            ExprKind::ArrowFn {
                params,
                ret_type,
                body,
                is_async,
                ..
            } => self.emit_contextual_arrow_fn(
                params,
                ret_type,
                body,
                &[],
                &callback_return,
                *is_async,
                true,
            )?,
            _ => self.emit_expr_as(callback, &callback_type)?,
        };
        // `emit_async_arrow_fn` records an environment destructor expecting a
        // `mark_owned_closure` consumer; this registration owns the context
        // itself, so consume and discard it to keep the field clean.
        let _ = self.pending_closure_drop_fn.take();

        let closure_ty = self.llvm_type(&callback_type).into_struct_type();
        let context = self.heap_alloc(closure_ty.into(), "test.context")?;
        self.builder.build_store(context, closure).unwrap();

        let wrapper = self.emit_test_wrapper(closure_ty, &callback_return)?;
        let drop_fn = self.declare_libc_fn("tyrus_drop_promise_closure_context", &[ptr_ty.into()], None);

        let mut params: Vec<BasicTypeEnum<'ctx>> = Vec::new();
        let mut call_args: Vec<BasicMetadataValueEnum<'ctx>> = Vec::new();
        if let Some(kind) = kind {
            params.push(i32_ty.into());
            call_args.push(i32_ty.const_int(kind as u64, false).into());
        }
        params.push(self.string_abi_type());
        params.push(ptr_ty.into());
        params.push(ptr_ty.into());
        params.push(ptr_ty.into());
        call_args.push(name_value.into());
        call_args.push(wrapper.as_global_value().as_pointer_value().into());
        call_args.push(context.into());
        call_args.push(drop_fn.as_global_value().as_pointer_value().into());

        let function = self.declare_libc_fn(runtime_name, &params, None);
        self.builder
            .build_call(function, &call_args, "test.registration")
            .map_err(|error| error.to_string())?;
        Ok(self.context.i8_type().const_zero().into())
    }

    /// Generate the `i32(ptr result, ptr context)` wrapper for one closure.
    ///
    /// The wrapper installs the same catch context contract the language's
    /// `try`/`catch` uses: `ctx.err_ptr`/`ctx.owned_ptr` point at local slots,
    /// and a `throw` inside the closure longjmps to the setjmp point with the
    /// thrown string already stored. The catch path writes it into the result
    /// slot's `message` (field 1) and returns 1. The normal path stores an
    /// async result into `promise` (field 2) and returns 0.
    fn emit_test_wrapper(
        &mut self,
        closure_ty: StructType<'ctx>,
        callback_return: &Type,
    ) -> Result<FunctionValue<'ctx>, String> {
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_ty = self.context.i32_type();
        let name = format!("__tyrus_test_wrapper_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;
        let wrapper_ty = i32_ty.fn_type(&[ptr_ty.into(), ptr_ty.into()], false);
        let wrapper = self.module.add_function(&name, wrapper_ty, None);
        let saved_block = self.builder.get_insert_block();

        let entry = self.context.append_basic_block(wrapper, "test.wrapper.entry");
        self.builder.position_at_end(entry);
        let result_ptr = wrapper.get_nth_param(0).unwrap().into_pointer_value();
        let context_ptr = wrapper.get_nth_param(1).unwrap().into_pointer_value();
        let context_value = self
            .builder
            .build_load(closure_ty, context_ptr, "test.wrapper.closure")
            .map_err(|error| error.to_string())?;

        let ctx_ty = self.catch_ctx_type();
        let err_slot = self
            .builder
            .build_alloca(self.string_type(), "test.wrapper.err")
            .unwrap();
        let ctx_slot = self
            .builder
            .build_alloca(ctx_ty, "test.wrapper.ctx")
            .unwrap();
        let owned_slot = self
            .builder
            .build_alloca(self.context.bool_type(), "test.wrapper.owned")
            .unwrap();
        self.builder
            .build_store(owned_slot, self.context.bool_type().const_zero())
            .unwrap();

        let catch_top_global = self.get_or_declare_catch_top();
        let catch_top_ptr = catch_top_global.as_pointer_value();

        let prev = self
            .builder
            .build_load(ptr_ty, catch_top_ptr, "test.wrapper.prev")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(
                self.builder
                    .build_struct_gep(ctx_ty, ctx_slot, 2, "test.wrapper.ctx.prev")
                    .map_err(|error| error.to_string())?,
                prev,
            )
            .unwrap();
        self.builder
            .build_store(
                self.builder
                    .build_struct_gep(ctx_ty, ctx_slot, 1, "test.wrapper.ctx.err_ptr")
                    .map_err(|error| error.to_string())?,
                err_slot,
            )
            .unwrap();
        self.builder
            .build_store(
                self.builder
                    .build_struct_gep(ctx_ty, ctx_slot, 3, "test.wrapper.ctx.owned_ptr")
                    .map_err(|error| error.to_string())?,
                owned_slot,
            )
            .unwrap();
        self.builder
            .build_store(catch_top_ptr, ctx_slot)
            .unwrap();

        let jbuf = self
            .builder
            .build_struct_gep(ctx_ty, ctx_slot, 0, "test.wrapper.jbuf")
            .map_err(|error| error.to_string())?;
        let setjmp = self.declare_setjmp();
        let setjmp_ret = self
            .builder
            .build_call(setjmp, &[jbuf.into()], "test.wrapper.setjmp")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| "internal: setjmp returned no value".to_string())?
            .into_int_value();
        let caught = self
            .builder
            .build_int_compare(
                IntPredicate::NE,
                setjmp_ret,
                i32_ty.const_zero(),
                "test.wrapper.caught",
            )
            .map_err(|error| error.to_string())?;

        let body_bb = self.context.append_basic_block(wrapper, "test.wrapper.body");
        let catch_bb = self.context.append_basic_block(wrapper, "test.wrapper.catch");
        self.builder
            .build_conditional_branch(caught, catch_bb, body_bb)
            .map_err(|error| error.to_string())?;

        // ── Normal path: call the closure and relay a returned promise ───────
        self.builder.position_at_end(body_bb);
        let context_value = context_value.into_struct_value();
        let function_ptr = self
            .builder
            .build_extract_value(context_value, 0, "test.wrapper.fn")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let environment = self
            .builder
            .build_extract_value(context_value, 1, "test.wrapper.env")
            .map_err(|error| error.to_string())?;
        let call = self
            .builder
            .build_indirect_call(
                self.llvm_closure_fn_type(&[], callback_return),
                function_ptr,
                &[environment.into()],
                "test.wrapper.call",
            )
            .map_err(|error| error.to_string())?;
        if matches!(callback_return, Type::Apply { name, .. } if name == "Promise") {
            let promise = call
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| "internal: async test lost its Promise".to_string())?;
            let promise_field = self
                .builder
                .build_struct_gep(
                    self.result_slot_type(),
                    result_ptr,
                    2,
                    "test.wrapper.promise",
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(promise_field, promise)
                .map_err(|error| error.to_string())?;
        }
        self.builder
            .build_store(catch_top_ptr, prev)
            .map_err(|error| error.to_string())?;
        self.builder
            .build_return(Some(&i32_ty.const_zero()))
            .map_err(|error| error.to_string())?;

        // ── Catch path: leave the thrown string in `result.message` and fail ─
        self.builder.position_at_end(catch_bb);
        self.builder
            .build_store(catch_top_ptr, prev)
            .map_err(|error| error.to_string())?;
        let message = self
            .builder
            .build_load(self.string_type(), err_slot, "test.wrapper.message")
            .map_err(|error| error.to_string())?;
        let message_field = self
            .builder
            .build_struct_gep(
                self.result_slot_type(),
                result_ptr,
                1,
                "test.wrapper.message",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(message_field, message)
            .map_err(|error| error.to_string())?;
        self.builder
            .build_return(Some(&i32_ty.const_int(1, false)))
            .map_err(|error| error.to_string())?;

        if let Some(block) = saved_block {
            self.builder.position_at_end(block);
        }
        Ok(wrapper)
    }

    /// The `TyrusTestResult` layout both wrapper paths write into:
    /// `{ i32 status, { ptr, i64 } message, ptr promise }`.
    fn result_slot_type(&self) -> StructType<'ctx> {
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        self.context.struct_type(
            &[
                self.context.i32_type().into(),
                self.string_type().into(),
                ptr_ty.into(),
            ],
            false,
        )
    }

    /// Handles a matcher chain like `expect(actual).toBe(expected)` (with any
    /// number of `.not` modifiers) from the method-call dispatch. Returns
    /// `Ok(None)` when the call is not such a chain, so normal method-call
    /// handling proceeds.
    pub(super) fn emit_test_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        use tyrus_core::test::*;

        // Peel the `.not` chain inward until the receiver is `expect(...)`. The
        // grammar spells `.not` without parentheses, so the parser represents
        // it as a field access (`expect(x).not.toBe(y)`), while an explicit
        // `.not(...)` call is a method call. Both form the inverted chain.
        let mut matchers: Vec<&str> = vec![method];
        let mut receiver = object;
        loop {
            match receiver.kind() {
                ExprKind::MethodCall {
                    object: inner_object,
                    method: inner_method,
                    ..
                }
                | ExprKind::FieldAccess {
                    object: inner_object,
                    field: inner_method,
                } if inner_method == NOT_MATCHER => {
                    matchers.push(NOT_MATCHER);
                    receiver = inner_object;
                }
                _ => break,
            }
        }
        let ExprKind::FnCall {
            callee,
            args: call_args,
            ..
        } = receiver.kind()
        else {
            return Ok(None);
        };
        if callee != EXPECT_TARGET {
            return Ok(None);
        }
        let actual = match call_args.first() {
            Some(actual) if call_args.len() == 1 => actual,
            _ => return Ok(None),
        };

        let matcher_name = matchers[0];
        let negative = matchers.len().saturating_sub(1) % 2 == 1;

        // `expect(x).not` as an effect only: keep the side effects of `x`.
        if matcher_name == NOT_MATCHER {
            self.emit_expr(actual)?;
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let actual_value = self.emit_expr(actual)?;
        let actual_ty = self
            .expr_type_hint(actual)
            .map(|ty| self.resolve_type(&ty))
            .unwrap_or(Type::Unknown);

        let passed = match matcher_name {
            "toBe" | "toEqual" | "toStrictEqual" => self.emit_test_equal(actual_value, args, &actual_ty, matcher_name)?,
            "toBeTruthy" => self.emit_test_truthy(actual_value, &actual_ty, true, matcher_name)?,
            "toBeFalsy" => self.emit_test_truthy(actual_value, &actual_ty, false, matcher_name)?,
            "toBeNull" => self.emit_test_nullness(actual_value, &actual_ty, false, matcher_name)?,
            "toBeDefined" => self.emit_test_nullness(actual_value, &actual_ty, true, matcher_name)?,
            "toBeUndefined" => self.emit_test_nullness(actual_value, &actual_ty, false, matcher_name)?,
            "toBeGreaterThan" | "toBeGreaterThanOrEqual" | "toBeLessThan" | "toBeLessThanOrEqual" => {
                self.emit_test_ordering(actual_value, args, &actual_ty, matcher_name)?
            }
            "toBeCloseTo" => self.emit_test_close_to(actual_value, args, &actual_ty, matcher_name)?,
            "toHaveLength" => self.emit_test_has_length(actual_value, args, &actual_ty, matcher_name)?,
            "toContain" => self.emit_test_contains(actual_value, args, &actual_ty, matcher_name)?,
            "toMatch" => self.emit_test_matches(actual_value, args, &actual_ty, matcher_name)?,
            _ => return Ok(None),
        };

        let passed = if negative {
            self.builder
                .build_not(passed, "test.matcher.negate")
                .map_err(|error| error.to_string())?
        } else {
            passed
        };

        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "internal: matcher outside a function".to_string())?;
        let fail = self.context.append_basic_block(function, "test.matcher.fail");
        let cont = self.context.append_basic_block(function, "test.matcher.cont");
        self.builder
            .build_conditional_branch(passed, cont, fail)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(fail);
        let message = Expr::synthetic(ExprKind::StrLit(format!(
            "expect(...).{matcher_name}(...) failed"
        )));
        self.emit_throw(&message, function)?;
        self.builder.position_at_end(cont);
        Ok(Some(self.context.i8_type().const_zero().into()))
    }

    // ── Individual matcher comparisons ───────────────────────────────────────

    fn emit_test_equal(
        &mut self,
        actual: BasicValueEnum<'ctx>,
        args: &[Expr],
        actual_ty: &Type,
        matcher_name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let expected = &args[0];
        match resolve_scalar_kind(actual_ty) {
            ScalarKind::Str => {
                let expected = self.emit_expr_as(expected, &Type::Str)?.into_struct_value();
                self.emit_string_equals(actual.into_struct_value(), expected, "test.equal")
            }
            ScalarKind::Int => {
                let expected = self.emit_expr(expected)?.into_int_value();
                self.coerce_int_eq(actual.into_int_value(), expected, "test.equal")
            }
            ScalarKind::Float => {
                let expected = self.emit_expr(expected)?.into_float_value();
                self.builder
                    .build_float_compare(
                        FloatPredicate::OEQ,
                        actual.into_float_value(),
                        expected,
                        "test.equal",
                    )
                    .map_err(|error| error.to_string())
            }
            ScalarKind::Bool => {
                let expected = self.emit_expr(expected)?.into_int_value();
                self.builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        actual.into_int_value(),
                        expected,
                        "test.equal",
                    )
                    .map_err(|error| error.to_string())
            }
            ScalarKind::Char => {
                let expected = self.emit_expr(expected)?.into_int_value();
                self.builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        actual.into_int_value(),
                        expected,
                        "test.equal",
                    )
                    .map_err(|error| error.to_string())
            }
            ScalarKind::Other => Err(format!(
                "error: `{matcher_name}` on a value of type `{actual_ty}` is not supported yet"
            )),
        }
    }

    fn emit_test_truthy(
        &mut self,
        actual: BasicValueEnum<'ctx>,
        actual_ty: &Type,
        truthy: bool,
        matcher_name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let passed = match resolve_scalar_kind(actual_ty) {
            ScalarKind::Str => {
                let len = self.string_byte_len(actual.into_struct_value())?;
                self.builder
                    .build_int_compare(
                        IntPredicate::UGT,
                        len,
                        self.usize_type().const_zero(),
                        "test.truthy",
                    )
                    .map_err(|error| error.to_string())?
            }
            ScalarKind::Int => {
                let value = actual.into_int_value();
                self.builder
                    .build_int_compare(
                        IntPredicate::NE,
                        value,
                        value.get_type().const_zero(),
                        "test.truthy",
                    )
                    .map_err(|error| error.to_string())?
            }
            ScalarKind::Float => {
                let value = actual.into_float_value();
                self.builder
                    .build_float_compare(
                        FloatPredicate::ONE,
                        value,
                        value.get_type().const_zero(),
                        "test.truthy",
                    )
                    .map_err(|error| error.to_string())?
            }
            ScalarKind::Bool | ScalarKind::Char => {
                let value = actual.into_int_value();
                self.builder
                    .build_int_compare(
                        IntPredicate::NE,
                        value,
                        value.get_type().const_zero(),
                        "test.truthy",
                    )
                    .map_err(|error| error.to_string())?
            }
            ScalarKind::Other => {
                if matches!(actual_ty, Type::Optional(_)) {
                    let is_null = self
                        .builder
                        .build_is_null(actual.into_pointer_value(), "test.truthy.null")
                        .map_err(|error| error.to_string())?;
                    self.builder
                        .build_not(is_null, "test.truthy")
                        .map_err(|error| error.to_string())?
                } else {
                    return Err(format!(
                        "error: `{matcher_name}` on a value of type `{actual_ty}` is not supported yet"
                    ));
                }
            }
        };
        if truthy {
            Ok(passed)
        } else {
            self.builder
                .build_not(passed, "test.falsy")
                .map_err(|error| error.to_string())
        }
    }

    fn emit_test_nullness(
        &mut self,
        actual: BasicValueEnum<'ctx>,
        actual_ty: &Type,
        defined: bool,
        matcher_name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let passed = if matches!(actual_ty, Type::Optional(_)) {
            let is_null = self
                .builder
                .build_is_null(actual.into_pointer_value(), "test.null")
                .map_err(|error| error.to_string())?;
            if defined {
                self.builder
                    .build_not(is_null, "test.defined")
                    .map_err(|error| error.to_string())?
            } else {
                is_null
            }
        } else if defined {
            self.context.bool_type().const_int(1, false)
        } else {
            self.context.bool_type().const_zero()
        };
        let _ = (actual, matcher_name);
        Ok(passed)
    }

    fn emit_test_ordering(
        &mut self,
        actual: BasicValueEnum<'ctx>,
        args: &[Expr],
        actual_ty: &Type,
        matcher_name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let expected = self.emit_expr(&args[0])?;
        match resolve_scalar_kind(actual_ty) {
            ScalarKind::Int => self
                .builder
                .build_int_compare(
                    int_ordering_predicate(actual_ty, matcher_name),
                    actual.into_int_value(),
                    expected.into_int_value(),
                    "test.ordering",
                )
                .map_err(|error| error.to_string()),
            ScalarKind::Float => {
                let predicate = match matcher_name {
                    "toBeGreaterThan" => FloatPredicate::OGT,
                    "toBeGreaterThanOrEqual" => FloatPredicate::OGE,
                    "toBeLessThan" => FloatPredicate::OLT,
                    "toBeLessThanOrEqual" => FloatPredicate::OLE,
                    _ => unreachable!(),
                };
                self.builder
                    .build_float_compare(
                        predicate,
                        actual.into_float_value(),
                        expected.into_float_value(),
                        "test.ordering",
                    )
                    .map_err(|error| error.to_string())
            }
            _ => Err(format!(
                "error: `{matcher_name}` on a value of type `{actual_ty}` is not supported yet"
            )),
        }
    }

    fn emit_test_close_to(
        &mut self,
        actual: BasicValueEnum<'ctx>,
        args: &[Expr],
        actual_ty: &Type,
        matcher_name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let ScalarKind::Float = resolve_scalar_kind(actual_ty) else {
            return Err(format!(
                "error: `{matcher_name}` expects a floating-point actual value, found `{actual_ty}`"
            ));
        };
        let expected = self.emit_expr(&args[0])?.into_float_value();
        let diff = self
            .builder
            .build_float_sub(actual.into_float_value(), expected, "test.closeto.diff")
            .map_err(|error| error.to_string())?;
        let threshold = self.context.f64_type().const_float(0.005);
        // `-0.005 < diff < 0.005`, avoiding an `fabs` call.
        let lower = self
            .builder
            .build_float_compare(
                FloatPredicate::OGT,
                diff,
                self.context.f64_type().const_float(-0.005),
                "test.closeto.lower",
            )
            .map_err(|error| error.to_string())?;
        let upper = self
            .builder
            .build_float_compare(FloatPredicate::OLT, diff, threshold, "test.closeto.upper")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_and(lower, upper, "test.closeto")
            .map_err(|error| error.to_string())
    }

    fn emit_test_has_length(
        &mut self,
        actual: BasicValueEnum<'ctx>,
        args: &[Expr],
        actual_ty: &Type,
        matcher_name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let expected = self.emit_expr(&args[0])?.into_int_value();
        let length = match transparent_codegen_type(actual_ty) {
            Type::Array(_) => self
                .builder
                .build_extract_value(actual.into_struct_value(), 1, "test.length.array")
                .map_err(|error| error.to_string())?
                .into_int_value(),
            Type::Str => self.string_byte_len(actual.into_struct_value())?,
            _ => {
                return Err(format!(
                    "error: `{matcher_name}` on a value of type `{actual_ty}` is not supported yet"
                ))
            }
        };
        let expected = self
            .builder
            .build_int_cast(expected, length.get_type(), "test.length.expected")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_int_compare(IntPredicate::EQ, length, expected, "test.length")
            .map_err(|error| error.to_string())
    }

    fn emit_test_contains(
        &mut self,
        actual: BasicValueEnum<'ctx>,
        args: &[Expr],
        actual_ty: &Type,
        matcher_name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        self.emit_test_substring(actual, args, actual_ty, matcher_name)
    }

    fn emit_test_matches(
        &mut self,
        actual: BasicValueEnum<'ctx>,
        args: &[Expr],
        actual_ty: &Type,
        matcher_name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        self.emit_test_substring(actual, args, actual_ty, matcher_name)
    }

    /// `toContain`/`toMatch` on strings lower to a substring check through
    /// `tyrus_string_index_of`; the deferred list documents that `toContain`
    /// on arrays and `toMatch` on expressions are not implemented yet.
    fn emit_test_substring(
        &mut self,
        actual: BasicValueEnum<'ctx>,
        args: &[Expr],
        actual_ty: &Type,
        matcher_name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        if !matches!(transparent_codegen_type(actual_ty), Type::Str) {
            return Err(format!(
                "error: `{matcher_name}` on a value of type `{actual_ty}` is not supported yet"
            ));
        }
        let needle = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
        let index_of = self.declare_libc_fn(
            "tyrus_string_index_of",
            &[self.string_abi_type(), self.string_abi_type()],
            Some(self.context.i64_type().into()),
        );
        let index = self
            .builder
            .build_call(
                index_of,
                &[actual.into_struct_value().into(), needle.into()],
                "test.substring",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| "internal: string search returned no value".to_string())?
            .into_int_value();
        self.builder
            .build_int_compare(
                IntPredicate::NE,
                index,
                self.context.i64_type().const_all_ones(),
                "test.substring.found",
            )
            .map_err(|error| error.to_string())
    }

    /// Comparison helper for same-width integer equality.
    fn coerce_int_eq(
        &self,
        left: IntValue<'ctx>,
        right: IntValue<'ctx>,
        name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let right = if left.get_type() != right.get_type() {
            self.builder
                .build_int_cast(right, left.get_type(), "test.equal.coerced")
                .map_err(|error| error.to_string())?
        } else {
            right
        };
        self.builder
            .build_int_compare(IntPredicate::EQ, left, right, name)
            .map_err(|error| error.to_string())
    }
}

/// Broad value categories the matchers dispatch on.
enum ScalarKind {
    Str,
    Int,
    Float,
    Bool,
    Char,
    Other,
}

fn resolve_scalar_kind(ty: &Type) -> ScalarKind {
    match ty {
        Type::Str | Type::Regex => ScalarKind::Str,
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
        | Type::Usize => ScalarKind::Int,
        Type::F32 | Type::F64 => ScalarKind::Float,
        Type::Bool => ScalarKind::Bool,
        Type::Char => ScalarKind::Char,
        _ => ScalarKind::Other,
    }
}

fn int_ordering_predicate(ty: &Type, matcher_name: &str) -> IntPredicate {
    let unsigned = matches!(
        ty,
        Type::U8 | Type::U16 | Type::U32 | Type::U64 | Type::U128 | Type::Usize
    );
    let lesser = matcher_name.starts_with("toBeLessThan");
    let or_equal = matcher_name.ends_with("OrEqual");
    match (unsigned, lesser, or_equal) {
        (true, true, true) => IntPredicate::ULE,
        (true, true, false) => IntPredicate::ULT,
        (true, false, true) => IntPredicate::UGE,
        (true, false, false) => IntPredicate::UGT,
        (false, true, true) => IntPredicate::SLE,
        (false, true, false) => IntPredicate::SLT,
        (false, false, true) => IntPredicate::SGE,
        (false, false, false) => IntPredicate::SGT,
    }
}