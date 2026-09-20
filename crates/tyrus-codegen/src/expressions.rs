//! Expression, closure, template literal, and operator emission.

use super::*;
use tyrus_core::ast::ExprKind;
use tyrus_core::span::Span;
use tyrus_decimal::Decimal;

/// Extract a compile-time integer value from a literal or negated literal,
/// used to widen out-of-`i32`-range initializers during inference.
fn codegen_const_int(expr: &Expr) -> Option<i128> {
    match expr.kind() {
        ExprKind::IntLit(value) => Some(*value),
        ExprKind::Neg(inner) => match inner.as_ref() {
            Expr {
                kind: ExprKind::IntLit(value),
                ..
            } => Some(-value),
            _ => None,
        },
        _ => None,
    }
}

/// Parse a decimal literal without routing through a binary float. The pair is
/// the temporary ABI representation `coefficient × 10^exponent`; runtime
/// arithmetic will apply the language precision and rounding contract.
fn codegen_decimal_literal(text: &str) -> Result<(i128, i32), String> {
    Decimal::parse(text)
        .map(|value| (value.coefficient, value.exponent))
        .ok_or_else(|| "decimal literal is outside the decimal range".to_string())
}

fn codegen_constant_decimal(expr: &Expr) -> Option<Result<Decimal, String>> {
    match expr.kind() {
        ExprKind::DecimalLit(value) => Some(codegen_decimal_literal(value.text()).map(
            |(coefficient, exponent)| Decimal {
                coefficient,
                exponent,
            },
        )),
        ExprKind::Neg(inner) => codegen_constant_decimal(inner).map(|value| {
            value.and_then(|value| {
                Decimal {
                    coefficient: value
                        .coefficient
                        .checked_neg()
                        .ok_or_else(|| "decimal result is out of range".to_string())?,
                    exponent: value.exponent,
                }
                .normalized()
                .map_err(|_| "decimal result is out of range".to_string())
            })
        }),
        ExprKind::FieldAccess { object, field } if matches!(object.kind(), ExprKind::Ident(name) if name == "decimal") =>
        {
            let coefficient = match field.as_str() {
                "MIN" => -Decimal::MAX_COEFFICIENT,
                "MAX" => Decimal::MAX_COEFFICIENT,
                _ => return None,
            };
            Some(Ok(Decimal {
                coefficient,
                exponent: Decimal::MAX_ADJUSTED_EXPONENT - 33,
            }))
        }
        ExprKind::BinOp { op, left, right } => {
            let left = codegen_constant_decimal(left)?;
            let right = codegen_constant_decimal(right)?;
            Some(left.and_then(|left| {
                right.and_then(|right| {
                    match op {
                        BinOp::Add => left.add(right),
                        BinOp::Sub => left.sub(right),
                        BinOp::Mul => left.mul(right),
                        BinOp::Div => left.div(right),
                        BinOp::Pow => left.pow(right),
                        _ => return Err("not a decimal arithmetic expression".to_string()),
                    }
                    .map_err(|error| format!("decimal constant evaluation failed: {error:?}"))
                })
            }))
        }
        _ => None,
    }
}

fn is_numeric_type(ty: &Type) -> bool {
    is_integer_type(ty) || is_float_type(ty)
}

fn promise_native_field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: false,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

fn promise_settled_codegen_type(payload: Type) -> Type {
    Type::Union(vec![
        Type::Object(vec![
            promise_native_field(
                "status",
                Type::Lit(Box::new(Expr::synthetic(ExprKind::StrLit(
                    "fulfilled".to_string(),
                )))),
            ),
            promise_native_field("value", payload),
        ]),
        Type::Object(vec![
            promise_native_field(
                "status",
                Type::Lit(Box::new(Expr::synthetic(ExprKind::StrLit(
                    "rejected".to_string(),
                )))),
            ),
            promise_native_field("reason", Type::Named("Error".to_string())),
        ]),
    ])
}

/// The inclusive bounds of an integer type. An upper bound of `None` means the
/// type reaches past `i128::MAX`, which only `u128` does, so no upper check is
/// representable in the 128-bit comparison the cast uses.
fn int_type_bounds(ty: &Type) -> Option<(i128, Option<i128>)> {
    Some(match transparent_codegen_type(ty) {
        Type::I8 => (i128::from(i8::MIN), Some(i128::from(i8::MAX))),
        Type::I16 => (i128::from(i16::MIN), Some(i128::from(i16::MAX))),
        Type::I32 => (i128::from(i32::MIN), Some(i128::from(i32::MAX))),
        Type::I64 | Type::Isize => (i128::from(i64::MIN), Some(i128::from(i64::MAX))),
        Type::I128 => (i128::MIN, Some(i128::MAX)),
        Type::U8 => (0, Some(i128::from(u8::MAX))),
        Type::U16 => (0, Some(i128::from(u16::MAX))),
        Type::U32 => (0, Some(i128::from(u32::MAX))),
        Type::U64 | Type::Usize => (0, Some(i128::from(u64::MAX))),
        Type::U128 => (0, None),
        _ => return None,
    })
}

fn int_type_bits(ty: &Type) -> Option<u32> {
    Some(match transparent_codegen_type(ty) {
        Type::I8 | Type::U8 => 8,
        Type::I16 | Type::U16 => 16,
        Type::I32 | Type::U32 => 32,
        Type::I64 | Type::Isize | Type::U64 | Type::Usize => 64,
        Type::I128 | Type::U128 => 128,
        _ => return None,
    })
}

fn exact_codegen_interface_match(expected_fields: &[Field], actual_fields: &[Field]) -> bool {
    expected_fields.len() == actual_fields.len()
        && expected_fields.iter().all(|expected| {
            !expected.optional
                && !expected.readonly
                && actual_fields
                    .iter()
                    .find(|actual| actual.name == expected.name)
                    .is_some_and(|actual| {
                        !actual.optional
                            && !actual.readonly
                            && transparent_codegen_type(&actual.ty)
                                == transparent_codegen_type(&expected.ty)
                    })
        })
        && actual_fields.iter().all(|actual| {
            expected_fields
                .iter()
                .any(|expected| expected.name == actual.name)
        })
}

impl<'ctx> Codegen<'ctx> {
    pub(super) fn native_value_slot(
        &self,
        ty: BasicTypeEnum<'ctx>,
        value: BasicValueEnum<'ctx>,
        name: &str,
    ) -> Result<PointerValue<'ctx>, String> {
        let slot = self
            .builder
            .build_alloca(ty, name)
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(slot, value)
            .map_err(|error| error.to_string())?;
        Ok(slot)
    }

    fn const_i128_value(&self, value: i128) -> IntValue<'ctx> {
        let bits = value as u128;
        self.context
            .i128_type()
            .const_int_arbitrary_precision(&[bits as u64, (bits >> 64) as u64])
    }

    fn const_u128_value(&self, value: u128) -> IntValue<'ctx> {
        self.context
            .i128_type()
            .const_int_arbitrary_precision(&[value as u64, (value >> 64) as u64])
    }

    /// Emit a call to the runtime panic helper (`tyrus_panic`), which reports the
    /// message on stderr and aborts. Error output must never go to stdout, which
    /// is reserved for the program's normal output. The current block is left
    /// terminated by `unreachable`; callers reposition the builder afterwards.
    pub(super) fn emit_runtime_panic(&self, message: &str) {
        let msg_ptr = self
            .builder
            .build_global_string_ptr(message, "panic.message")
            .unwrap();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let panic_fn = self.declare_libc_fn("tyrus_panic", &[ptr_type.into()], None);
        self.builder
            .build_call(panic_fn, &[msg_ptr.as_pointer_value().into()], "")
            .unwrap();
        self.builder.build_unreachable().unwrap();
    }

    /// Emit a runtime check that the divisor is not zero, then abort on failure.
    pub(super) fn emit_zero_check(&self, divisor: IntValue<'ctx>, message: &str) {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("internal: zero check outside function");
        let zero_block = self.context.append_basic_block(function, "div.zero");
        let ok_block = self.context.append_basic_block(function, "div.ok");
        let is_zero = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                divisor,
                divisor.get_type().const_zero(),
                "divisor_zero",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(is_zero, zero_block, ok_block)
            .unwrap();
        self.builder.position_at_end(zero_block);
        self.emit_runtime_panic(message);
        self.builder.position_at_end(ok_block);
    }

    fn expr_is_known_non_zero(&self, expr: &Expr) -> bool {
        matches!(expr.kind(), ExprKind::Ident(name) if self.load_non_zero_var(name))
    }

    /// Emit an overflow check after a signed integer operation.
    /// `same_sign_operands`: true for Add, false for Sub.
    /// Checks if the operands have the expected sign relationship but the result
    /// has a different sign from the operands.
    ///
    /// Emitted in every profile. It used to be skipped in release, which made
    /// `i32.MAX + 1` abort under test and silently produce `i32.MIN` in
    /// production, a debug run then said nothing about the program that ships.
    pub(super) fn emit_signed_overflow_check(
        &self,
        a: IntValue<'ctx>,
        b: IntValue<'ctx>,
        result: IntValue<'ctx>,
        same_sign_operands: bool,
        op_name: &str,
    ) {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("internal: overflow check outside function");
        let overflow_block = self.context.append_basic_block(function, "overflow.error");
        let ok_block = self.context.append_basic_block(function, "overflow.ok");

        let zero = a.get_type().const_zero();
        let a_sign = self
            .builder
            .build_int_compare(IntPredicate::SLT, a, zero, "a_sign")
            .unwrap();
        let b_sign = self
            .builder
            .build_int_compare(IntPredicate::SLT, b, zero, "b_sign")
            .unwrap();
        let r_sign = self
            .builder
            .build_int_compare(IntPredicate::SLT, result, zero, "r_sign")
            .unwrap();
        // operands_same_sign = (a_sign == b_sign)
        let operands_same_sign = self
            .builder
            .build_xor(a_sign, b_sign, "operands_same_sign")
            .unwrap();
        let operands_same_sign = self
            .builder
            .build_not(operands_same_sign, "operands_same_sign_not")
            .unwrap();
        // If we expect same sign (Add): operands_same_sign must be true.
        // If we expect different sign (Sub): operands_same_sign must be false.
        let expected = if same_sign_operands {
            operands_same_sign
        } else {
            self.builder
                .build_not(operands_same_sign, "expected_diff_sign")
                .unwrap()
        };
        // result sign differs from operand signs
        let sign_diff = self.builder.build_xor(a_sign, r_sign, "sign_diff").unwrap();
        let overflow = self
            .builder
            .build_and(expected, sign_diff, "overflow")
            .unwrap();
        self.builder
            .build_conditional_branch(overflow, overflow_block, ok_block)
            .unwrap();

        self.builder.position_at_end(overflow_block);
        let message = format!("tyrus runtime error: integer overflow in `{op_name}`");
        self.emit_runtime_panic(&message);
        self.builder.position_at_end(ok_block);
    }

    /// Aborts when an integer cast would not preserve the value, in every
    /// profile: `as T` is defined as value-preserving, and a check that only
    /// runs in debug would make that promise hold under test and not in
    /// production. Use `as T?` to recover from a value that does not fit.
    /// Whether a value survives depends on the bounds of both types, not on
    /// their widths: a negative number does not fit a `u32` of the same width,
    /// and a `u64` above `i64::MAX` does not fit an `i64`. The predicate is the
    /// one the fallible cast uses, so `as T` and `as T?` agree on what fits and
    /// only differ in what they do about it.
    pub(super) fn emit_integer_cast_range_check(
        &self,
        value: IntValue<'ctx>,
        source: Option<&Type>,
        target: &Type,
    ) {
        let source = match source {
            Some(source) if is_integer_type(source) => transparent_codegen_type(source).clone(),
            // With no type hint the width of the value is all there is to go on,
            // so it is read as a signed integer of that width.
            _ => match value.get_type().get_bit_width() {
                8 => Type::I8,
                16 => Type::I16,
                32 => Type::I32,
                64 => Type::I64,
                128 => Type::I128,
                _ => return,
            },
        };
        let Some(fits) = self.numeric_cast_fits(value.into(), &source, target) else {
            return;
        };
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("internal: range check outside function");
        let error_block = self
            .context
            .append_basic_block(function, "cast.range.error");
        let ok_block = self.context.append_basic_block(function, "cast.range.ok");
        self.builder
            .build_conditional_branch(fits, ok_block, error_block)
            .unwrap();

        self.builder.position_at_end(error_block);
        let message = format!("tyrus runtime error: value out of range for `{target}`");
        self.emit_runtime_panic(&message);
        self.builder.position_at_end(ok_block);
    }

    /// Abort when an integer being converted into a `char` is not a Unicode
    /// scalar value. `u32 as char` is checked for the same reason a narrowing
    /// integer cast is: the value may not fit what the target can hold. The
    /// fallible form (`as char?`) branches on the same predicate and yields
    /// absence instead of aborting.
    pub(super) fn emit_char_range_check(&self, value: IntValue<'ctx>, source: &Type) {
        let fits = self.emit_char_fits(value, source);
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("internal: char range check outside function");
        let error_block = self.context.append_basic_block(function, "cast.char.error");
        let ok_block = self.context.append_basic_block(function, "cast.char.ok");
        self.builder
            .build_conditional_branch(fits, ok_block, error_block)
            .unwrap();

        self.builder.position_at_end(error_block);
        self.emit_runtime_panic("tyrus runtime error: value is not a valid `char`");
        self.builder.position_at_end(ok_block);
    }

    /// Recognizes a `styleText` use and lowers it to `tyrus_style(open, text,
    /// close)`, resolving the ANSI open sequence at compile time. Returns `None`
    /// when `expr` is not a `styleText` expression.
    fn emit_style_text(&mut self, expr: &Expr) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let form = {
            let is_style_text = |name: &str| name == "styleText" && self.load_var(name).is_none();
            tyrus_core::style_text::as_style_text(expr, &is_style_text)
        }?;
        match form {
            tyrus_core::style_text::StyleTextForm::Styled { styles, text } => {
                Some(self.emit_style_text_call(&styles, text))
            }
            _ => Some(Err(
                "internal: malformed styleText reached codegen".to_string()
            )),
        }
    }

    fn emit_style_text_call(
        &mut self,
        styles: &[String],
        text: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let open = tyrus_core::style_text::ansi_open(styles)
            .map_err(|name| format!("internal: unknown text style `{name}`"))?;
        let text_value = self.emit_expr(text)?;
        let open_ptr = self
            .const_string_abi(&open, "style.open")
            .into_struct_value();
        let close_ptr = self
            .const_string_abi(tyrus_core::style_text::ANSI_RESET, "style.close")
            .into_struct_value();
        let style_fn = self.declare_libc_fn(
            "tyrus_style",
            &[
                self.string_abi_type(),
                self.string_abi_type(),
                self.string_abi_type(),
            ],
            Some(self.string_abi_type()),
        );
        Ok(self
            .builder
            .build_call(
                style_fn,
                &[open_ptr.into(), text_value.into(), close_ptr.into()],
                "styled",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    fn emit_figlet(&mut self, expr: &Expr) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let form = {
            let is_figlet = |name: &str| name == "figlet" && self.load_var(name).is_none();
            tyrus_core::figlet::as_figlet(expr, &is_figlet)
        }?;
        match form {
            tyrus_core::figlet::FigletForm::Rendered { text, font } => {
                Some(self.emit_figlet_call(text, font))
            }
            _ => Some(Err("internal: malformed figlet reached codegen".to_string())),
        }
    }

    fn emit_figlet_call(
        &mut self,
        text: &Expr,
        font: Option<&str>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let text_value = self.emit_expr(text)?;
        let font = font.unwrap_or(tyrus_core::figlet::DEFAULT_FONT);
        let font_ptr = self
            .const_string_abi(font, "figlet.font")
            .into_struct_value();
        let figlet_fn = self.declare_libc_fn(
            "tyrus_figlet",
            &[self.string_abi_type(), self.string_abi_type()],
            Some(self.string_abi_type()),
        );
        Ok(self
            .builder
            .build_call(figlet_fn, &[text_value.into(), font_ptr.into()], "figlet")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    fn emit_array_static_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        if !matches!(object.kind(), ExprKind::Ident(name) if name == "Array")
            || self.load_var("Array").is_some()
        {
            return None;
        }
        // `Array.of(a, b, ...)` is an array literal; `Array.from(arr)` copies.
        if method == "of" {
            let element = match self.infer_array_literal_type(args) {
                Some(element) => element,
                None => return Some(Err("error: cannot infer Array.of element type".to_string())),
            };
            return Some(self.emit_array_literal(args, &element));
        }
        if method == "from" {
            let Some(source) = args.first() else {
                return Some(Err("error: Array.from expects 1 argument".to_string()));
            };
            let Some(array_ty) = self.expr_type_hint(source) else {
                return Some(Err("error: cannot infer Array.from source type".to_string()));
            };
            let Type::Array(element) = transparent_codegen_type(&array_ty) else {
                return Some(Err(
                    "error: Array.from requires an array argument".to_string()
                ));
            };
            let element = element.as_ref().clone();
            // Copy via a full slice. Calling `emit_array_method` directly
            // skips the ordinary `emit_method_call` dispatch, which is what
            // registers an allocating method's result as owned (gated on
            // `array_method_allocates`), nothing else claims this fresh
            // array, so `Array.from` leaked its copy every time.
            let result = self
                .emit_array_method(source, "values", &[])
                .map_err(|_| format!("error: cannot copy array of `{element}`"));
            return Some(result.inspect(|&value| {
                self.record_owned_native_result(value, Type::Array(Box::new(element)));
            }));
        }
        if method == "withCapacity" {
            // The element type must come from the expected type context
            // (variable annotation). Without it, we cannot determine the
            // element size for allocation.
            return Some(Err(
                "error: `Array.withCapacity` requires a type annotation (e.g. `const arr: i32[] = Array.withCapacity(10)`)".to_string()
            ));
        }
        if method != "isArray" {
            return Some(Err(format!("error: unknown Array method `{method}`")));
        }
        let Some(arg) = args.first() else {
            return Some(Err(
                "error: method `Array.isArray` expects 1 argument, but 0 were provided".to_string(),
            ));
        };
        if args.len() != 1 {
            return Some(Err(format!(
                "error: method `Array.isArray` expects 1 argument, but {} were provided",
                args.len()
            )));
        }
        let is_array = self
            .expr_type_hint(arg)
            .is_some_and(|ty| matches!(transparent_codegen_type(&ty), Type::Array(_)));
        Some(self.emit_expr(arg).map(|_| {
            self.context
                .bool_type()
                .const_int(is_array as u64, false)
                .into()
        }))
    }

    fn emit_array_with_capacity(
        &mut self,
        args: &[Expr],
        element: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let Some(capacity_expr) = args.first() else {
            return Err("error: Array.withCapacity expects 1 argument".to_string());
        };
        let capacity = self.emit_expr_as(capacity_expr, &Type::Usize)?;
        let i64_type = self.context.i64_type();
        let capacity_i64 = self
            .builder
            .build_int_cast(capacity.into_int_value(), i64_type, "capacity_i64")
            .map_err(|e| format!("error: failed to cast capacity: {e}"))?;
        let llvm_element = self.llvm_type(element);
        let element_size = llvm_element
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;
        let element_size_i64 = self
            .builder
            .build_int_cast(element_size, i64_type, "element_size_i64")
            .map_err(|e| format!("error: failed to cast element size: {e}"))?;
        let array_type = self.context.struct_type(
            &[
                self.context
                    .ptr_type(inkwell::AddressSpace::default())
                    .into(),
                self.usize_type().into(),
                self.usize_type().into(),
            ],
            false,
        );
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let output_alloca = self.entry_alloca(array_type, "with_capacity.output")?;
        let function = self.declare_libc_fn(
            "tyrus_array_with_capacity",
            &[i64_type.into(), i64_type.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let status = self
            .builder
            .build_call(
                function,
                &[
                    capacity_i64.into(),
                    element_size_i64.into(),
                    output_alloca.into(),
                ],
                "with_capacity_status",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .ok_or("error: tyrus_array_with_capacity did not return a status")?
            .into_int_value();
        self.emit_abort_if_negative(status, "withCapacity", "array.constructor")?;
        let result = self
            .builder
            .build_load(array_type, output_alloca, "with_capacity.array")
            .unwrap();
        self.record_owned_native_result(result, Type::Array(Box::new(element.clone())));
        Ok(result)
    }

    /// Frees the `T?` box built for an argument a native call only borrows.
    ///
    /// Coercing a bare value into `T?` allocates the box in the caller, and
    /// every native that takes an optional argument reads it before returning:
    /// a timeout is copied before the operation is spawned. An argument that
    /// already was a `T?` is a box its binding owns, and `null` builds none, so
    /// neither is released here.
    pub(super) fn release_borrowed_optional_argument(
        &mut self,
        argument: &Expr,
        value: BasicValueEnum<'ctx>,
    ) {
        if matches!(argument.kind(), ExprKind::Null | ExprKind::None) {
            return;
        }
        let source_is_optional = self
            .expr_type_hint(argument)
            .map(|hint| self.resolve_type(&hint))
            .is_some_and(|hint| matches!(transparent_codegen_type(&hint), Type::Optional(_)));
        if source_is_optional || !value.is_pointer_value() {
            return;
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[value.into()], "native.optional.argument.release")
            .unwrap();
    }

    /// Releases a `T[]?` argument a native call only borrowed.
    ///
    /// Coercing an array written at the call into `T[]?` builds both the array
    /// and the box around it, and the native copies what it needs before it
    /// returns. [`Self::release_borrowed_optional_argument`] frees the box
    /// alone, which left the array inside it behind. An argument that already
    /// was an optional belongs to its binding and is left alone.
    pub(super) fn release_borrowed_optional_array_argument(
        &mut self,
        argument: &Expr,
        value: BasicValueEnum<'ctx>,
        element: &Type,
    ) -> Result<(), String> {
        if matches!(argument.kind(), ExprKind::Null | ExprKind::None) || !value.is_pointer_value() {
            return Ok(());
        }
        let source_is_optional = self
            .expr_type_hint(argument)
            .map(|hint| self.resolve_type(&hint))
            .is_some_and(|hint| matches!(transparent_codegen_type(&hint), Type::Optional(_)));
        if source_is_optional {
            return Ok(());
        }
        let array_type = Type::Array(Box::new(element.clone()));
        let array = self
            .builder
            .build_load(
                self.llvm_type(&array_type),
                value.into_pointer_value(),
                "native.optional.array.argument",
            )
            .map_err(|error| error.to_string())?;
        self.emit_async_cleanup_source_expression(array, &array_type, argument)?;
        self.release_borrowed_optional_argument(argument, value);
        Ok(())
    }

    fn emit_promise_all_array_drop(
        &mut self,
        payload: &Type,
    ) -> Result<FunctionValue<'ctx>, String> {
        let payload = self.resolve_type(payload);
        let symbol = format!("__tyrus_drop_promise_all_array_{}", mangle_type(&payload));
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
        let boxed = function.get_first_param().unwrap().into_pointer_value();
        self.emit_async_drop_value_in_place(function, boxed, &Type::Array(Box::new(payload)))?;
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder.build_call(free, &[boxed.into()], "").unwrap();
        self.builder.build_return(None).unwrap();
        if let Some(block) = outer_block {
            self.builder.position_at_end(block);
        }
        Ok(function)
    }

    fn emit_promise_settled_array_drop(
        &mut self,
        payload: &Type,
        settled: &Type,
    ) -> Result<FunctionValue<'ctx>, String> {
        let Type::Union(variants) = settled else {
            return Err("internal: Promise.allSettled result is not a union".to_string());
        };
        let fulfilled_value_index = self
            .struct_field_index(&variants[0], "value")
            .expect("fulfilled result always has a value field");
        let rejected_reason_index = self
            .struct_field_index(&variants[1], "reason")
            .expect("rejected result always has a reason field");
        let error_message_index = self
            .struct_field_index(&Type::Named("Error".to_string()), "message")
            .expect("Error always has a message field");
        let symbol = format!("__tyrus_drop_settled_array_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.module.add_function(
            &symbol,
            self.context.void_type().fn_type(&[pointer.into()], false),
            None,
        );
        let entry = self.context.append_basic_block(function, "entry");
        let loop_check = self.context.append_basic_block(function, "loop.check");
        let loop_body = self.context.append_basic_block(function, "loop.body");
        let fulfilled = self.context.append_basic_block(function, "fulfilled");
        let rejected = self.context.append_basic_block(function, "rejected");
        let next = self.context.append_basic_block(function, "next");
        let done = self.context.append_basic_block(function, "done");
        let outer_block = self.builder.get_insert_block();
        self.builder.position_at_end(entry);
        let boxed = function.get_nth_param(0).unwrap().into_pointer_value();
        let array_type = self.llvm_type(&Type::Array(Box::new(settled.clone())));
        let array = self
            .builder
            .build_load(array_type, boxed, "settled.array")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "settled.data")
            .unwrap()
            .into_pointer_value();
        let len = self
            .builder
            .build_extract_value(array, 1, "settled.len")
            .unwrap()
            .into_int_value();
        let index = self
            .builder
            .build_alloca(self.usize_type(), "settled.index")
            .unwrap();
        self.builder
            .build_store(index, self.usize_type().const_zero())
            .unwrap();
        self.builder.build_unconditional_branch(loop_check).unwrap();
        self.builder.position_at_end(loop_check);
        let current = self
            .builder
            .build_load(self.usize_type(), index, "settled.index.current")
            .unwrap()
            .into_int_value();
        let has_next = self
            .builder
            .build_int_compare(IntPredicate::ULT, current, len, "settled.has.next")
            .unwrap();
        self.builder
            .build_conditional_branch(has_next, loop_body, done)
            .unwrap();
        self.builder.position_at_end(loop_body);
        let slot = unsafe {
            self.builder
                .build_gep(self.llvm_type(settled), data, &[current], "settled.item")
                .unwrap()
        };
        let tag = self.load_union_tag(variants, slot)?;
        let is_rejected = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                tag,
                self.context.i8_type().const_int(1, false),
                "settled.is.rejected",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(is_rejected, rejected, fulfilled)
            .unwrap();
        self.builder.position_at_end(fulfilled);
        let fulfilled_result =
            self.load_union_payload(variants, slot, &variants[0], "settled.fulfilled")?;
        let fulfilled_value = self
            .builder
            .build_extract_value(
                fulfilled_result.into_struct_value(),
                fulfilled_value_index,
                "settled.fulfilled.value",
            )
            .map_err(|error| error.to_string())?;
        let fulfilled_slot = self
            .builder
            .build_alloca(self.llvm_type(payload), "settled.fulfilled.slot")
            .unwrap();
        self.builder
            .build_store(fulfilled_slot, fulfilled_value)
            .unwrap();
        self.emit_async_drop_value_in_place(function, fulfilled_slot, payload)?;
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(next).unwrap();
        }
        self.builder.position_at_end(rejected);
        let rejected_value = self
            .load_union_payload(variants, slot, &variants[1], "settled.rejected")?
            .into_struct_value();
        let reason = self
            .builder
            .build_extract_value(rejected_value, rejected_reason_index, "settled.reason")
            .unwrap()
            .into_struct_value();
        let message = self
            .builder
            .build_extract_value(reason, error_message_index, "settled.reason.message")
            .unwrap();
        self.emit_string_release(message.into_struct_value())?;
        let free = self.declare_libc_fn(
            "free",
            &[self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .into()],
            None,
        );
        self.builder.build_unconditional_branch(next).unwrap();
        self.builder.position_at_end(next);
        let incremented = self
            .builder
            .build_int_add(
                current,
                self.usize_type().const_int(1, false),
                "settled.index.next",
            )
            .unwrap();
        self.builder.build_store(index, incremented).unwrap();
        self.builder.build_unconditional_branch(loop_check).unwrap();
        self.builder.position_at_end(done);
        self.builder.build_call(free, &[data.into()], "").unwrap();
        self.builder.build_call(free, &[boxed.into()], "").unwrap();
        self.builder.build_return(None).unwrap();
        if let Some(block) = outer_block {
            self.builder.position_at_end(block);
        }
        Ok(function)
    }

    fn emit_promise_static_method(
        &mut self,
        object: &Expr,
        method: &str,
        type_args: &[Type],
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        if !matches!(object.kind(), ExprKind::Ident(name) if name == "Promise")
            || self.load_var("Promise").is_some()
        {
            return None;
        }
        Some((|| {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let result = match method {
                "reject" => {
                    let Some(error) = args.first() else {
                        return Err(
                            "error: `Promise.reject` expects an `Error` or message".to_string()
                        );
                    };
                    let error_type = self.expr_type_hint(error).map(|ty| self.resolve_type(&ty));
                    // An `Error` rejects with its `code` as well as its message, so
                    // an awaiting `catch (error)` reads the code that was given
                    // instead of `ERR_RUNTIME`.
                    if matches!(&error_type, Some(Type::Named(name)) if name == "Error")
                        || (error_type.is_none() && matches!(error.kind(), ExprKind::ObjectLit(_)))
                    {
                        let value = self
                            .emit_expr_as(error, &Type::Named("Error".to_string()))?
                            .into_struct_value();
                        let message = self
                            .builder
                            .build_extract_value(value, 0, "promise.reject.message")
                            .unwrap();
                        let code = self
                            .builder
                            .build_extract_value(value, 1, "promise.reject.code")
                            .unwrap();
                        let pending = self.declare_libc_fn(
                            "tyrus_promise_pending",
                            &[],
                            Some(pointer.into()),
                        );
                        let promise = self
                            .builder
                            .build_call(pending, &[], "promise.reject.pending")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        let reject = self.declare_libc_fn(
                            "tyrus_promise_reject_pending_structured",
                            &[
                                pointer.into(),
                                self.string_abi_type(),
                                self.string_abi_type(),
                            ],
                            Some(self.context.i32_type().into()),
                        );
                        self.builder
                            .build_call(
                                reject,
                                &[promise.into(), code.into(), message.into()],
                                "promise.reject.structured",
                            )
                            .unwrap();
                        return Ok(promise);
                    }
                    let message = match error_type {
                        Some(Type::Named(name)) if name == "AggregateError" => {
                            let value = self
                                .emit_expr_as(error, &Type::Named(name))?
                                .into_struct_value();
                            self.builder
                                .build_extract_value(value, 0, "promise.reject.message")
                                .unwrap()
                                .into_struct_value()
                        }
                        _ => self.emit_expr_as(error, &Type::Str)?.into_struct_value(),
                    };
                    let reject = self.declare_libc_fn(
                        "tyrus_promise_reject",
                        &[self.string_abi_type()],
                        Some(pointer.into()),
                    );
                    self.builder
                        .build_call(reject, &[message.into()], "promise.reject")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                }
                "resolve" => {
                    let Some(value) = args.first() else {
                        let resolve = self.declare_libc_fn(
                            "tyrus_promise_resolve_void",
                            &[],
                            Some(pointer.into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(resolve, &[], "promise.resolve.void")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    };
                    if matches!(self.expr_type_hint(value).map(|ty| self.resolve_type(&ty)), Some(Type::Apply { name, .. }) if name == "Promise")
                    {
                        let promise = self.emit_expr(value)?.into_pointer_value();
                        let retain = self.declare_libc_fn(
                            "tyrus_promise_retain",
                            &[pointer.into()],
                            Some(pointer.into()),
                        );
                        self.builder
                            .build_call(retain, &[promise.into()], "promise.resolve.flatten")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap()
                    } else {
                        let ty = type_args
                            .first()
                            .cloned()
                            .or_else(|| self.expr_type_hint(value))
                            .ok_or_else(|| {
                                "error: cannot infer `Promise.resolve` payload type".to_string()
                            })?;
                        let emitted = self.emit_expr_as(value, &ty)?;
                        let emitted = if matches!(transparent_codegen_type(&ty), Type::Str) {
                            self.emit_string_clone(
                                emitted.into_struct_value(),
                                "promise.resolve.string.clone",
                            )?
                        } else {
                            emitted
                        };
                        // The box now owns the payload, and the drop function
                        // below is what releases it. A `string` was cloned just
                        // above, so the original stays with whoever produced it;
                        // everything else is moved in as it stands, which means
                        // the end-of-statement sweep must let go of it.
                        // `Promise.resolve<i32[]>([1, 2, 3])` had the sweep free
                        // the literal's buffer while the promise still pointed
                        // at it, and awaiting it read freed memory.
                        if !matches!(transparent_codegen_type(&ty), Type::Str) {
                            self.forget_owned_native_result(emitted);
                        }
                        let payload =
                            self.heap_alloc(self.llvm_type(&ty), "promise.resolve.payload")?;
                        self.builder.build_store(payload, emitted).unwrap();
                        let drop_symbol = match transparent_codegen_type(&ty) {
                            Type::Str => "tyrus_drop_async_string",
                            Type::Array(element) if element.is_copy() => {
                                "tyrus_drop_async_copy_array"
                            }
                            _ => "tyrus_drop_async_box",
                        };
                        let drop_payload =
                            self.declare_libc_fn(drop_symbol, &[pointer.into()], None);
                        let resolve = self.declare_libc_fn(
                            "tyrus_promise_resolve",
                            &[pointer.into(), pointer.into()],
                            Some(pointer.into()),
                        );
                        self.builder
                            .build_call(
                                resolve,
                                &[
                                    payload.into(),
                                    drop_payload.as_global_value().as_pointer_value().into(),
                                ],
                                "promise.resolve",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap()
                    }
                }
                "all" | "race" | "any" | "allSettled" => {
                    let Some(values) = args.first() else {
                        return Err(format!("error: `Promise.{method}` expects an array"));
                    };
                    let payload = type_args.first().cloned().or_else(|| {
                        let Type::Array(element) = self.expr_type_hint(values)? else {
                            return None;
                        };
                        let Type::Apply { name, args } = element.as_ref() else {
                            return None;
                        };
                        (name == "Promise").then(|| args.first().cloned()).flatten()
                    });
                    let array = self.emit_expr(values)?.into_struct_value();
                    let data = self
                        .builder
                        .build_extract_value(array, 0, "promise.inputs.data")
                        .unwrap();
                    let len = self
                        .builder
                        .build_extract_value(array, 1, "promise.inputs.len")
                        .unwrap();
                    let symbol = match method {
                        "all" => "tyrus_promise_all_typed",
                        "race" => "tyrus_promise_race",
                        "any" => "tyrus_promise_any",
                        _ => "tyrus_promise_all_settled_typed",
                    };
                    let mut call_args = vec![data.into(), len.into()];
                    let param_types = if method == "all" {
                        let payload = payload.ok_or_else(|| {
                            "error: cannot infer `Promise.all` payload type".to_string()
                        })?;
                        let (element_size, _) = self.type_layout(&payload);
                        // Only `void` may be unsized: its result is a `void[]`
                        // with the input count as length and no buffer, which
                        // is what waiting on several `pipeTo()` calls produces.
                        let void_payload = matches!(
                            transparent_codegen_type(&self.resolve_type(&payload)),
                            Type::Void
                        );
                        if element_size == 0 && !void_payload {
                            return Err(format!(
                                "error: `Promise.all` payload `{payload}` has no native size"
                            ));
                        }
                        if !void_payload
                            && !payload.is_copy()
                            && !self.async_owned_value_supported(&payload)
                        {
                            return Err(format!(
                                "error: `Promise.all` payload `{payload}` is not supported by native code generation"
                            ));
                        }
                        // A `void[]` owns only its box: the buffer is null and
                        // there are no elements to release, which is exactly
                        // what the drop glue of a Copy array does.
                        let drop_payload = if void_payload {
                            Type::U8
                        } else {
                            payload.clone()
                        };
                        let drop_array = self.emit_promise_all_array_drop(&drop_payload)?;
                        call_args.push(
                            self.usize_type()
                                .const_int(element_size as u64, false)
                                .into(),
                        );
                        call_args.push(drop_array.as_global_value().as_pointer_value().into());
                        vec![
                            pointer.into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            pointer.into(),
                        ]
                    } else if method == "allSettled" {
                        let payload = payload.ok_or_else(|| {
                            "error: cannot infer `Promise.allSettled` payload type".to_string()
                        })?;
                        if !payload.is_copy() && !self.async_owned_value_supported(&payload) {
                            return Err(format!(
                                "error: `Promise.allSettled` payload `{payload}` is not supported by native code generation"
                            ));
                        }
                        let settled = promise_settled_codegen_type(payload.clone());
                        let Type::Union(variants) = &settled else {
                            unreachable!()
                        };
                        let (element_size, element_align) = self.type_layout(&payload);
                        let (result_size, _) = self.type_layout(&settled);
                        let (_, fulfilled_align) = self.type_layout(&variants[0]);
                        let payload_offset = 1_usize.div_ceil(fulfilled_align) * fulfilled_align;
                        // The `"fulfilled"`/`"rejected"` status sits at
                        // `payload_offset`, and what follows it starts after
                        // the status's own size, asked of the representation
                        // rather than assumed to be a pointer's width, which is
                        // what it stopped being.
                        let (status_size, _) = self.type_layout(&Type::Str);
                        let fulfilled_value_offset =
                            payload_offset + status_size.div_ceil(element_align) * element_align;
                        let (_, error_align) = self.type_layout(&Type::Named("Error".to_string()));
                        let rejected_reason_offset =
                            payload_offset + status_size.div_ceil(error_align) * error_align;
                        // `Error` is `message` then `code`; the runtime writes the
                        // code a rejection without one has at this offset.
                        let rejected_code_offset = rejected_reason_offset
                            + status_size.div_ceil(error_align) * error_align;
                        let drop_array =
                            self.emit_promise_settled_array_drop(&payload, &settled)?;
                        for value in [
                            element_size,
                            result_size,
                            payload_offset,
                            fulfilled_value_offset,
                            rejected_reason_offset,
                            rejected_code_offset,
                        ] {
                            call_args.push(self.usize_type().const_int(value as u64, false).into());
                        }
                        call_args.push(drop_array.as_global_value().as_pointer_value().into());
                        vec![
                            pointer.into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            pointer.into(),
                        ]
                    } else {
                        vec![pointer.into(), self.usize_type().into()]
                    };
                    let combinator =
                        self.declare_libc_fn(symbol, &param_types, Some(pointer.into()));
                    let result = self
                        .builder
                        .build_call(combinator, &call_args, &format!("promise.{method}"))
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    if let ExprKind::ArrayLit(elements) = values.kind() {
                        let promise_free =
                            self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
                        for (index, element) in elements.iter().enumerate() {
                            if !self.owned_promise_expression(element) {
                                continue;
                            }
                            let element_pointer = unsafe {
                                self.builder
                                    .build_gep(
                                        pointer,
                                        data.into_pointer_value(),
                                        &[self.usize_type().const_int(index as u64, false)],
                                        "promise.input.owned",
                                    )
                                    .unwrap()
                            };
                            let promise = self
                                .builder
                                .build_load(pointer, element_pointer, "promise.input.release")
                                .unwrap();
                            self.builder
                                .build_call(promise_free, &[promise.into()], "")
                                .unwrap();
                        }
                        let free = self.declare_libc_fn("free", &[pointer.into()], None);
                        self.builder.build_call(free, &[data.into()], "").unwrap();
                    }
                    result
                }
                "withResolvers" => {
                    let payload = type_args.first().cloned().ok_or_else(|| {
                        "error: `Promise.withResolvers` requires an explicit payload type during native code generation"
                            .to_string()
                    })?;
                    let capability_fn = self.declare_libc_fn(
                        "tyrus_promise_with_resolvers",
                        &[],
                        Some(pointer.into()),
                    );
                    let capability = self
                        .builder
                        .build_call(capability_fn, &[], "promise.capability")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_pointer_value();
                    let promise_fn = self.declare_libc_fn(
                        "tyrus_promise_capability_promise",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    let promise = self
                        .builder
                        .build_call(
                            promise_fn,
                            &[capability.into()],
                            "promise.capability.promise",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    let capability_free = self.declare_libc_fn(
                        "tyrus_promise_capability_free",
                        &[pointer.into()],
                        None,
                    );
                    self.builder
                        .build_call(capability_free, &[capability.into()], "")
                        .unwrap();
                    let promise_pointer = promise.into_pointer_value();

                    let resolve_type = Type::Function {
                        params: vec![payload.clone()],
                        ret: Box::new(Type::Void),
                    };
                    let reject_type = Type::Function {
                        params: vec![Type::Named("Error".to_string())],
                        ret: Box::new(Type::Void),
                    };
                    let resolve_fn_type =
                        self.llvm_closure_fn_type(std::slice::from_ref(&payload), &Type::Void);
                    let resolve_name =
                        format!("__tyrus_capability_resolve_{}", self.arrow_fn_count);
                    self.arrow_fn_count += 1;
                    let resolve_fn = self
                        .module
                        .add_function(&resolve_name, resolve_fn_type, None);
                    let resolve_entry = self.context.append_basic_block(resolve_fn, "entry");
                    let outer_block = self.builder.get_insert_block();
                    self.builder.position_at_end(resolve_entry);
                    let resolve_promise = resolve_fn.get_nth_param(0).unwrap().into_pointer_value();
                    let mut resolve_value = resolve_fn.get_nth_param(1).unwrap();
                    if matches!(transparent_codegen_type(&payload), Type::Str) {
                        resolve_value = self.emit_string_clone(
                            resolve_value.into_struct_value(),
                            "promise.capability.string.clone",
                        )?;
                    }
                    let boxed =
                        self.heap_alloc(self.llvm_type(&payload), "promise.capability.payload")?;
                    self.builder.build_store(boxed, resolve_value).unwrap();
                    let drop_symbol = match transparent_codegen_type(&payload) {
                        Type::Str => "tyrus_drop_async_string",
                        Type::Array(element) if element.is_copy() => "tyrus_drop_async_copy_array",
                        _ if payload.is_copy() => "tyrus_drop_async_box",
                        _ => {
                            return Err(format!(
                                "error: `Promise.withResolvers` payload `{payload}` is not supported by native code generation"
                            ));
                        }
                    };
                    let drop_payload = self.declare_libc_fn(drop_symbol, &[pointer.into()], None);
                    let settle = self.declare_libc_fn(
                        "tyrus_promise_fulfill_owned",
                        &[pointer.into(), pointer.into(), pointer.into()],
                        Some(self.context.i32_type().into()),
                    );
                    self.builder
                        .build_call(
                            settle,
                            &[
                                resolve_promise.into(),
                                boxed.into(),
                                drop_payload.as_global_value().as_pointer_value().into(),
                            ],
                            "promise.capability.resolve",
                        )
                        .unwrap();
                    self.builder.build_return(None).unwrap();

                    let reject_fn_type =
                        self.llvm_closure_fn_type(&[Type::Named("Error".to_string())], &Type::Void);
                    let reject_name = format!("__tyrus_capability_reject_{}", self.arrow_fn_count);
                    self.arrow_fn_count += 1;
                    let reject_fn = self.module.add_function(&reject_name, reject_fn_type, None);
                    let reject_entry = self.context.append_basic_block(reject_fn, "entry");
                    self.builder.position_at_end(reject_entry);
                    let reject_promise = reject_fn.get_nth_param(0).unwrap().into_pointer_value();
                    let error = reject_fn.get_nth_param(1).unwrap().into_struct_value();
                    let message = self
                        .builder
                        .build_extract_value(error, 0, "promise.capability.error.message")
                        .unwrap();
                    let reject = self.declare_libc_fn(
                        "tyrus_promise_reject_pending",
                        &[pointer.into(), self.string_abi_type()],
                        Some(self.context.i32_type().into()),
                    );
                    self.builder
                        .build_call(
                            reject,
                            &[reject_promise.into(), message.into()],
                            "promise.capability.reject",
                        )
                        .unwrap();
                    self.builder.build_return(None).unwrap();
                    if let Some(block) = outer_block {
                        self.builder.position_at_end(block);
                    }

                    let mut resolve_closure = self
                        .llvm_type(&resolve_type)
                        .into_struct_type()
                        .const_zero();
                    resolve_closure = self
                        .builder
                        .build_insert_value(
                            resolve_closure,
                            resolve_fn.as_global_value().as_pointer_value(),
                            0,
                            "promise.capability.resolve.function",
                        )
                        .unwrap()
                        .into_struct_value();
                    resolve_closure = self
                        .builder
                        .build_insert_value(
                            resolve_closure,
                            promise_pointer,
                            1,
                            "promise.capability.resolve.environment",
                        )
                        .unwrap()
                        .into_struct_value();
                    let mut reject_closure =
                        self.llvm_type(&reject_type).into_struct_type().const_zero();
                    reject_closure = self
                        .builder
                        .build_insert_value(
                            reject_closure,
                            reject_fn.as_global_value().as_pointer_value(),
                            0,
                            "promise.capability.reject.function",
                        )
                        .unwrap()
                        .into_struct_value();
                    reject_closure = self
                        .builder
                        .build_insert_value(
                            reject_closure,
                            promise_pointer,
                            1,
                            "promise.capability.reject.environment",
                        )
                        .unwrap()
                        .into_struct_value();
                    let result_type = Type::Object(vec![
                        Field {
                            name: "promise".to_string(),
                            ty: Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![payload],
                            },
                            readonly: false,
                            optional: false,
                            decorators: Vec::new(),
                            span: Span::DUMMY,
                        },
                        Field {
                            name: "resolve".to_string(),
                            ty: resolve_type,
                            readonly: false,
                            optional: false,
                            decorators: Vec::new(),
                            span: Span::DUMMY,
                        },
                        Field {
                            name: "reject".to_string(),
                            ty: reject_type,
                            readonly: false,
                            optional: false,
                            decorators: Vec::new(),
                            span: Span::DUMMY,
                        },
                    ]);
                    let mut result = self.llvm_type(&result_type).into_struct_type().const_zero();
                    result = self
                        .builder
                        .build_insert_value(result, promise, 0, "promise.capability.result.promise")
                        .unwrap()
                        .into_struct_value();
                    result = self
                        .builder
                        .build_insert_value(
                            result,
                            resolve_closure,
                            1,
                            "promise.capability.result.resolve",
                        )
                        .unwrap()
                        .into_struct_value();
                    self.builder
                        .build_insert_value(
                            result,
                            reject_closure,
                            2,
                            "promise.capability.result.reject",
                        )
                        .unwrap()
                        .into_struct_value()
                        .into()
                }
                _ => {
                    return Err(format!(
                        "error: Promise.{method} codegen is not implemented"
                    ));
                }
            };
            Ok(result)
        })())
    }

    pub(super) fn emit_promise_instance_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let object_type = self
            .expr_type_hint(object)
            .map(|ty| self.resolve_type(&ty))?;
        let Type::Apply {
            name,
            args: promise_args,
        } = object_type
        else {
            return None;
        };
        if name != "Promise" || promise_args.len() != 1 {
            return None;
        }
        let payload = promise_args[0].clone();
        if !matches!(method, "then" | "catch" | "finally") {
            return Some(Err(format!("error: unknown Promise method `{method}`")));
        }
        Some((|| {
            let callback = args
                .first()
                .ok_or_else(|| format!("error: `Promise.{method}` expects a callback argument"))?;
            let callback_params = match method {
                "then" if matches!(payload, Type::Void) => Vec::new(),
                "then" => vec![payload.clone()],
                "catch" => vec![Type::Named("Error".to_string())],
                _ => Vec::new(),
            };
            let callback_return = self
                .infer_callback_return_type(callback, &callback_params)
                .unwrap_or(Type::Void);
            let callback_type = Type::Function {
                params: callback_params.clone(),
                ret: Box::new(callback_return.clone()),
            };
            let closure = match callback.kind() {
                ExprKind::ArrowFn {
                    is_async,
                    params,
                    ret_type,
                    body,
                    ..
                } => self.emit_contextual_arrow_fn(
                    params,
                    ret_type,
                    body,
                    &callback_params,
                    &callback_return,
                    *is_async,
                    true,
                )?,
                _ => self.emit_expr_as(callback, &callback_type)?,
            };
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let closure_type = self.llvm_type(&callback_type).into_struct_type();
            let context = self.heap_alloc(closure_type.into(), "promise.callback.context")?;
            self.builder
                .build_store(context, closure)
                .map_err(|error| error.to_string())?;

            let adapter_name = format!("__tyrus_promise_{method}_{}", self.arrow_fn_count);
            self.arrow_fn_count += 1;
            // `catch` receives the rejection message by value, the runtime
            // hands the callback a string, not a pointer to one, while `then`
            // receives a pointer to the boxed payload.
            let adapter_type = match method {
                "finally" => pointer.fn_type(&[pointer.into()], false),
                "catch" => pointer.fn_type(&[self.string_abi_type().into(), pointer.into()], false),
                _ => pointer.fn_type(&[pointer.into(), pointer.into()], false),
            };
            let adapter = self.module.add_function(&adapter_name, adapter_type, None);
            let entry = self.context.append_basic_block(adapter, "entry");
            let outer_block = self.builder.get_insert_block();
            self.builder.position_at_end(entry);
            let context_param = adapter
                .get_nth_param(if method == "finally" { 0 } else { 1 })
                .unwrap()
                .into_pointer_value();
            let loaded_closure = self
                .builder
                .build_load(closure_type, context_param, "promise.callback")
                .map_err(|error| error.to_string())?
                .into_struct_value();
            let function = self
                .builder
                .build_extract_value(loaded_closure, 0, "promise.callback.function")
                .unwrap()
                .into_pointer_value();
            let environment = self
                .builder
                .build_extract_value(loaded_closure, 1, "promise.callback.environment")
                .unwrap();
            let mut callback_args = vec![environment.into()];
            if method == "then" && !matches!(payload, Type::Void) {
                let value_ptr = adapter.get_nth_param(0).unwrap().into_pointer_value();
                let value = self
                    .builder
                    .build_load(self.llvm_type(&payload), value_ptr, "promise.then.value")
                    .map_err(|error| error.to_string())?;
                callback_args.push(value.into());
            } else if method == "catch" {
                let message = adapter.get_nth_param(0).unwrap().into_struct_value();
                let error_type = self.llvm_type(&Type::Named("Error".to_string()));
                let error = self
                    .builder
                    .build_insert_value(
                        error_type.into_struct_type().const_zero(),
                        message,
                        0,
                        "promise.catch.error",
                    )
                    .map_err(|error| error.to_string())?;
                // The callback receives only the rejection's text, so the
                // code is the one a rejection that named none has.
                let error = self
                    .builder
                    .build_insert_value(
                        error,
                        self.const_string_abi("ERR_RUNTIME", "promise.catch.error.code"),
                        1,
                        "promise.catch.error.code",
                    )
                    .map_err(|error| error.to_string())?
                    .into_struct_value();
                callback_args.push(error.into());
            }
            let call = self
                .builder
                .build_indirect_call(
                    self.llvm_closure_fn_type(&callback_params, &callback_return),
                    function,
                    &callback_args,
                    "promise.callback.call",
                )
                .map_err(|error| error.to_string())?;
            let returned = if let Type::Apply { name, .. } = &callback_return {
                if name == "Promise" {
                    call.try_as_basic_value()
                        .basic()
                        .ok_or("internal: Promise callback lost its returned Promise")?
                        .into_pointer_value()
                } else {
                    return Err(format!(
                        "error: unsupported Promise callback return type `{callback_return}`"
                    ));
                }
            } else if matches!(callback_return, Type::Void) {
                let resolve =
                    self.declare_libc_fn("tyrus_promise_resolve_void", &[], Some(pointer.into()));
                self.builder
                    .build_call(resolve, &[], "promise.callback.resolve.void")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_pointer_value()
            } else {
                let mut value = call
                    .try_as_basic_value()
                    .basic()
                    .ok_or("internal: Promise callback lost its return value")?;
                if matches!(transparent_codegen_type(&callback_return), Type::Str) {
                    value = self.emit_string_clone(
                        value.into_struct_value(),
                        "promise.callback.string.clone",
                    )?;
                }
                let boxed =
                    self.heap_alloc(self.llvm_type(&callback_return), "promise.callback.payload")?;
                self.builder
                    .build_store(boxed, value)
                    .map_err(|error| error.to_string())?;
                let drop_symbol = match transparent_codegen_type(&callback_return) {
                    Type::Str => "tyrus_drop_async_string",
                    Type::Array(element) if element.is_copy() => "tyrus_drop_async_copy_array",
                    _ if callback_return.is_copy() => "tyrus_drop_async_box",
                    _ => {
                        return Err(format!(
                            "error: Promise callback return `{callback_return}` is not supported by native code generation"
                        ));
                    }
                };
                let drop_payload = self.declare_libc_fn(drop_symbol, &[pointer.into()], None);
                let resolve = self.declare_libc_fn(
                    "tyrus_promise_resolve",
                    &[pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        resolve,
                        &[
                            boxed.into(),
                            drop_payload.as_global_value().as_pointer_value().into(),
                        ],
                        "promise.callback.resolve",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_pointer_value()
            };
            self.builder.build_return(Some(&returned)).unwrap();
            if let Some(block) = outer_block {
                self.builder.position_at_end(block);
            }

            let source = self.emit_expr(object)?.into_pointer_value();
            let runtime_symbol = match method {
                "then" => "tyrus_promise_then",
                "catch" => "tyrus_promise_catch",
                _ => "tyrus_promise_finally",
            };
            let runtime = self.declare_libc_fn(
                runtime_symbol,
                &[
                    pointer.into(),
                    pointer.into(),
                    pointer.into(),
                    pointer.into(),
                ],
                Some(pointer.into()),
            );
            let drop_context = self.declare_libc_fn(
                "tyrus_drop_promise_closure_context",
                &[pointer.into()],
                None,
            );
            let result = self
                .builder
                .build_call(
                    runtime,
                    &[
                        source.into(),
                        adapter.as_global_value().as_pointer_value().into(),
                        context.into(),
                        drop_context.as_global_value().as_pointer_value().into(),
                    ],
                    &format!("promise.{method}"),
                )
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap();
            if self.owned_promise_expression(object) {
                let free = self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
                self.builder.build_call(free, &[source.into()], "").unwrap();
            }
            Ok(result)
        })())
    }

    pub(super) fn owned_promise_expression(&self, expression: &Expr) -> bool {
        matches!(
            expression.kind(),
            ExprKind::FnCall { .. } | ExprKind::MethodCall { .. }
        ) && self.expr_type_hint(expression).is_some_and(|ty| {
            matches!(
                self.resolve_type(&ty),
                Type::Apply { name, args } if name == "Promise" && args.len() == 1
            )
        })
    }

    /// `JoinHandle<T>` reuses `Promise<T>`'s exact runtime representation: an
    /// opaque, refcounted `*mut TyrusPromise`. `spawn` hands back the pointer
    /// the task closure already returned (see `__tyrus_task_spawn` above),
    /// so `.join()` only needs to retain it and let the caller own the
    /// returned `Promise<T>` independently of the handle's own lifetime.
    pub(super) fn emit_join_handle_instance_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let object_type = self
            .expr_type_hint(object)
            .map(|ty| self.resolve_type(&ty))?;
        let Type::Apply {
            name,
            args: handle_args,
        } = object_type
        else {
            return None;
        };
        if name != "JoinHandle" || handle_args.len() != 1 {
            return None;
        }
        if !matches!(method, "join" | "abort") {
            return Some(Err(format!("error: unknown JoinHandle method `{method}`")));
        }
        if !args.is_empty() {
            return Some(Err(format!(
                "error: `JoinHandle.{method}` expects 0 arguments, found {}",
                args.len()
            )));
        }
        Some((|| {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let source = self.emit_expr(object)?.into_pointer_value();
            if method == "abort" {
                // Reuses the cooperative-cancellation primitive `cancel`
                // already built for `tyrus:task` in Fase 2 instead of a
                // second cancellation mechanism: `JoinHandle<T>` is the same
                // `*mut TyrusPromise` a plain `Promise<T>` is, so the exact
                // same `tyrus_task_cancel` runtime call applies. Unlike
                // `.join()`, `abort()` does not consume the handle, the
                // caller keeps `handle` and may still `await handle.join()`
                // afterward to observe the cancellation, mirroring how
                // `cancel(promise, reason)` never frees `promise` either.
                let reason = self
                    .const_string_abi("Aborted by caller", "join_handle.abort.reason")
                    .into_struct_value();
                let i64_type = self.context.i64_type();
                let cancel = self.declare_libc_fn(
                    "tyrus_task_cancel",
                    &[pointer.into(), self.string_abi_type(), i64_type.into()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        cancel,
                        &[
                            source.into(),
                            reason.into(),
                            i64_type.const_int(u64::MAX, false).into(),
                        ],
                        "join_handle.abort",
                    )
                    .unwrap();
                return Ok(self.context.i32_type().const_zero().into());
            }
            // `.join()` consumes the handle, mirrors real Rust, where
            // `JoinHandle::join` takes `self` by value, rather than
            // retaining a second reference and leaving the original to leak:
            // `handle` is the *only* `*mut TyrusPromise` reference this
            // `JoinHandle<T>` ever held, so forwarding it as-is (no retain,
            // no free-after) transfers ownership to whatever awaits the
            // result, with nothing left over to release. The borrow checker
            // enforces the "exactly once" half of that (`maybe_move` in
            // `borrow_checker.rs`): a second `.join()`/`.abort()` on the same
            // handle is `E0382`, use of a moved value, not a runtime bug.
            Ok(source.into())
        })())
    }

    pub(super) fn owned_join_handle_expression(&self, expression: &Expr) -> bool {
        matches!(
            expression.kind(),
            ExprKind::FnCall { .. } | ExprKind::MethodCall { .. }
        ) && self.expr_type_hint(expression).is_some_and(|ty| {
            matches!(
                self.resolve_type(&ty),
                Type::Apply { name, args } if name == "JoinHandle" && args.len() == 1
            )
        })
    }

    /// Whether `expression` is a fresh `Mutex<T>(...)` constructor call: the
    /// only shape a plain (non-capture) `const mutex = Mutex<T>(value);`
    /// ever has. `emit_async_clone_value_into` retains this exact case, so
    /// the pre-retain reference, `value` here, the register the
    /// constructor call itself returned, must be freed right back off, or
    /// the retain becomes a permanent extra reference the `Mutex<T>` can
    /// never reach zero from.
    pub(super) fn owned_mutex_expression(&self, expression: &Expr) -> bool {
        matches!(expression.kind(), ExprKind::FnCall { .. })
            && self.expr_type_hint(expression).is_some_and(|ty| {
                matches!(
                    self.resolve_type(&ty),
                    Type::Apply { name, args } if name == "Mutex" && args.len() == 1
                )
            })
    }

    /// Whether `expression` is a fresh `RwLock<T>(...)` constructor call.
    /// Mirrors `owned_mutex_expression` exactly, same rationale.
    pub(super) fn owned_rwlock_expression(&self, expression: &Expr) -> bool {
        matches!(expression.kind(), ExprKind::FnCall { .. })
            && self.expr_type_hint(expression).is_some_and(|ty| {
                matches!(
                    self.resolve_type(&ty),
                    Type::Apply { name, args } if name == "RwLock" && args.len() == 1
                )
            })
    }

    /// Whether `expression` is a fresh `Semaphore(...)` constructor call.
    /// Mirrors `owned_mutex_expression`, except `Semaphore` is `Type::Named`
    /// (no type parameter), not `Type::Apply`.
    /// Releases a `string` built for a native call's argument, once the call
    /// has read it.
    ///
    /// Every one of these runtime entry points copies the text on the calling
    /// thread, because the work outlives the call: `address.as_str().to_owned()`
    /// is the first thing each of them does. So the value built for the
    /// argument has no reader left the moment the call returns, and nothing was
    /// releasing it. A URL written inline, as `fetch.get(`${base}/note`)`,
    /// leaked one string per request, while the same call with the URL in a
    /// binding was clean, which is what made it read as a style question rather
    /// than a leak.
    ///
    /// The distinction is the whole point of routing through the
    /// expression-aware cleanup rather than freeing what was handed over: a
    /// binding passed in stays the caller's, and only an allocation made for
    /// this call is given up. Inside an async frame it also settles *where* the
    /// release goes, which is why the inline form used to fail to compile at
    /// all in a nested closure: with no registration consumed here, the pending
    /// entry was swept later, from a block that did not dominate the value.
    pub(super) fn emit_native_string_argument_release(
        &mut self,
        value: StructValue<'ctx>,
        expression: &Expr,
    ) -> Result<(), String> {
        self.emit_async_cleanup_source_expression(value.into(), &Type::Str, expression)
    }

    pub(super) fn owned_semaphore_expression(&self, expression: &Expr) -> bool {
        matches!(expression.kind(), ExprKind::FnCall { .. })
            && self.expr_type_hint(expression).is_some_and(|ty| {
                matches!(
                    self.resolve_type(&ty),
                    Type::Named(name) if name == "Semaphore"
                )
            })
    }

    /// Whether `expression` is the call that produced a fresh `HttpServer`.
    ///
    /// `app.start(port)` is the only expression in the language that hands back
    /// a server reference nobody else holds; naming an existing binding, or
    /// reading one out of a field, does not. The distinction is what tells a
    /// reference that still needs an owner from one that already has one.
    pub(super) fn owned_http_server_expression(&self, expression: &Expr) -> bool {
        matches!(expression.kind(), ExprKind::MethodCall { method, .. } if method == "start")
            && self.expr_type_hint(expression).is_some_and(|ty| {
                matches!(
                    self.resolve_type(&ty),
                    Type::Named(name) if name == "HttpServer"
                )
            })
    }

    /// Whether `expression` constructs a fresh optional box around a unique
    /// synchronization guard. Async frame cloning allocates a replacement box
    /// and moves the unique handle into it, so the source box itself must be
    /// freed without running its inner drop glue.
    pub(super) fn owned_optional_sync_guard_expression(&self, expression: &Expr) -> bool {
        let ExprKind::MethodCall { method, .. } = expression.kind() else {
            return false;
        };
        if !matches!(
            method.as_str(),
            "tryLock" | "tryRead" | "tryWrite" | "tryAcquire"
        ) {
            return false;
        }
        self.expr_type_hint(expression).is_some_and(|ty| {
            let Type::Optional(inner) = self.resolve_type(&ty) else {
                return false;
            };
            matches!(
                transparent_codegen_type(&inner),
                Type::Apply { name, args }
                    if args.len() == 1
                        && matches!(name.as_str(), "MutexGuard" | "RwReadGuard" | "RwWriteGuard")
            ) || matches!(
                transparent_codegen_type(&inner),
                Type::Named(name) if name == "SemaphorePermit"
            )
        })
    }

    pub(super) fn emit_sender_instance_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let object_type = self
            .expr_type_hint(object)
            .map(|ty| self.resolve_type(&ty))?;
        let Type::Apply {
            name,
            args: sender_args,
        } = object_type
        else {
            return None;
        };
        if name != "Sender" || sender_args.len() != 1 {
            return None;
        }
        let payload_ty = sender_args[0].clone();
        if !matches!(method, "send" | "trySend") {
            return Some(Err(format!("error: unknown Sender method `{method}`")));
        }
        Some((|| {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let value = args
                .first()
                .ok_or_else(|| format!("error: `Sender.{method}` expects a value argument"))?;
            let emitted = self.emit_expr_as(value, &payload_ty)?;
            let emitted = if matches!(transparent_codegen_type(&payload_ty), Type::Str) {
                self.emit_string_clone(emitted.into_struct_value(), "channel.send.string.clone")?
            } else {
                emitted
            };
            let boxed = self.heap_alloc(self.llvm_type(&payload_ty), "channel.send.payload")?;
            self.builder
                .build_store(boxed, emitted)
                .map_err(|error| error.to_string())?;
            let drop_symbol = match transparent_codegen_type(&payload_ty) {
                Type::Str => "tyrus_drop_async_string",
                Type::Array(element) if element.is_copy() => "tyrus_drop_async_copy_array",
                _ if payload_ty.is_copy() => "tyrus_drop_async_box",
                _ => {
                    return Err(format!(
                        "error: channel payload `{payload_ty}` is not supported by native code generation"
                    ));
                }
            };
            let drop_payload = self.declare_libc_fn(drop_symbol, &[pointer.into()], None);
            let sender = self.emit_expr(object)?.into_pointer_value();
            if method == "send" {
                let send = self.declare_libc_fn(
                    "tyrus_channel_send",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                Ok(self
                    .builder
                    .build_call(
                        send,
                        &[
                            sender.into(),
                            boxed.into(),
                            drop_payload.as_global_value().as_pointer_value().into(),
                        ],
                        "channel.send",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap())
            } else {
                let try_send = self.declare_libc_fn(
                    "tyrus_channel_try_send",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                let accepted = self
                    .builder
                    .build_call(
                        try_send,
                        &[
                            sender.into(),
                            boxed.into(),
                            drop_payload.as_global_value().as_pointer_value().into(),
                        ],
                        "channel.try_send",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                let boolean = self
                    .builder
                    .build_int_truncate(accepted, self.context.bool_type(), "channel.try_send.bool")
                    .map_err(|error| error.to_string())?;
                Ok(boolean.into())
            }
        })())
    }

    pub(super) fn emit_receiver_instance_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let object_type = self
            .expr_type_hint(object)
            .map(|ty| self.resolve_type(&ty))?;
        let Type::Apply {
            name,
            args: receiver_args,
        } = object_type
        else {
            return None;
        };
        if name != "Receiver" || receiver_args.len() != 1 {
            return None;
        }
        if !matches!(method, "recv" | "tryRecv" | "close") {
            return Some(Err(format!("error: unknown Receiver method `{method}`")));
        }
        if !args.is_empty() {
            return Some(Err(format!(
                "error: `Receiver.{method}` expects 0 arguments, found {}",
                args.len()
            )));
        }
        Some((|| {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let receiver = self.emit_expr(object)?.into_pointer_value();
            match method {
                "recv" => {
                    let recv = self.declare_libc_fn(
                        "tyrus_channel_recv",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    Ok(self
                        .builder
                        .build_call(recv, &[receiver.into()], "channel.recv")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                }
                "tryRecv" => {
                    // The runtime already hands back `null` for "nothing
                    // available" or a boxed payload otherwise, exactly the
                    // same representation `T?` already uses at the LLVM
                    // level, so the raw pointer is the `Optional<T>` value.
                    let try_recv = self.declare_libc_fn(
                        "tyrus_channel_try_recv",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    Ok(self
                        .builder
                        .build_call(try_recv, &[receiver.into()], "channel.try_recv")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                }
                _ => {
                    let close =
                        self.declare_libc_fn("tyrus_channel_close", &[pointer.into()], None);
                    self.builder
                        .build_call(close, &[receiver.into()], "")
                        .unwrap();
                    // `close` is typed `void`; like `JoinHandle.abort()` above,
                    // this dummy value is only ever discarded as a statement.
                    Ok(self.context.i32_type().const_zero().into())
                }
            }
        })())
    }

    pub(super) fn emit_stream_instance_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let object_type = self
            .expr_type_hint(object)
            .map(|ty| self.resolve_type(&ty))?;
        let Type::Apply {
            name,
            args: stream_args,
        } = object_type
        else {
            return None;
        };
        let valid_stream = match name.as_str() {
            "ReadableStream" | "WritableStream" => stream_args.len() == 1,
            "DuplexStream" | "TransformStream" => stream_args.len() == 2,
            _ => false,
        };
        if !valid_stream {
            return None;
        }
        let payload_ty = stream_args[0].clone();
        Some((|| {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let stream = self.emit_expr(object)?.into_pointer_value();
            // Composite and process stream accessors return a retained
            // capability. A method call only needs that reference until the
            // runtime has cloned the handle into its operation, so release a
            // temporary receiver immediately after dispatch. In async code a
            // generic pending-result registration is intentionally suppressed
            // because it cannot cross suspension; leaving this accessor-owned
            // reference to the statement-end sweep therefore leaked every
            // `duplex.readable.read()` and `duplex.writable.write()` receiver.
            let receiver_is_owned = self.forget_owned_native_result(stream.into())
                || self.owned_stream_capability_expression(object);
            let result = match (name.as_str(), method) {
                ("ReadableStream", "read") if args.is_empty() => {
                    let read = self.declare_libc_fn(
                        "tyrus_readable_stream_read",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    Ok(self
                        .builder
                        .build_call(read, &[stream.into()], "stream.read")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                }
                ("ReadableStream", "pipeTo") if args.len() == 1 => {
                    let destination = self.emit_expr(&args[0])?.into_pointer_value();
                    let destination_is_owned = self.forget_owned_native_result(destination.into())
                        || self.owned_stream_capability_expression(&args[0]);
                    let pipe = self.declare_libc_fn(
                        "tyrus_readable_stream_pipe_to",
                        &[pointer.into(), pointer.into()],
                        Some(pointer.into()),
                    );
                    let result = self
                        .builder
                        .build_call(pipe, &[stream.into(), destination.into()], "stream.pipe_to")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    if destination_is_owned {
                        let free = self.declare_libc_fn(
                            "tyrus_writable_stream_free",
                            &[pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(free, &[destination.into()], "")
                            .unwrap();
                    }
                    Ok(result)
                }
                ("WritableStream", "write") if args.len() == 1 => {
                    let value = self.emit_expr_as(&args[0], &payload_ty)?;
                    let boxed =
                        self.heap_alloc(self.llvm_type(&payload_ty), "stream.write.payload")?;
                    let value = match transparent_codegen_type(&payload_ty) {
                        Type::Str => {
                            let clone = self.emit_string_clone(
                                value.into_struct_value(),
                                "stream.write.string.clone",
                            )?;
                            self.builder
                                .build_store(boxed, clone)
                                .map_err(|error| error.to_string())?;
                            // The clone now belongs to the stream, which drops
                            // it after consumption. The source remains borrowed.
                            self.forget_owned_native_result(clone);
                            clone
                        }
                        Type::Array(element) if element.is_copy() => {
                            // Calls borrow their arguments. Give the stream an
                            // independent buffer instead of transferring a
                            // local's allocation: the operation may consume it
                            // before the async frame drops that local.
                            self.emit_async_clone_value_into(boxed, value, &payload_ty)?;
                            self.emit_async_cleanup_source_expression(
                                value,
                                &payload_ty,
                                &args[0],
                            )?;
                            value
                        }
                        _ => {
                            self.builder
                                .build_store(boxed, value)
                                .map_err(|error| error.to_string())?;
                            value
                        }
                    };
                    let drop_symbol = match transparent_codegen_type(&payload_ty) {
                        Type::Str => "tyrus_drop_async_string",
                        Type::Array(element) if element.is_copy() => "tyrus_drop_async_copy_array",
                        _ if payload_ty.is_copy() => "tyrus_drop_async_box",
                        _ => {
                            return Err(format!(
                                "error: stream payload `{payload_ty}` is not supported by native code generation"
                            ));
                        }
                    };
                    let drop_payload = self.declare_libc_fn(drop_symbol, &[pointer.into()], None);
                    let bytes = match transparent_codegen_type(&payload_ty) {
                        Type::Array(element)
                            if matches!(transparent_codegen_type(element), Type::U8) =>
                        {
                            self.builder
                                .build_extract_value(
                                    value.into_struct_value(),
                                    1,
                                    "stream.write.bytes",
                                )
                                .unwrap()
                                .into_int_value()
                        }
                        _ => self
                            .llvm_type(&payload_ty)
                            .size_of()
                            .unwrap_or_else(|| self.usize_type().const_int(1, false)),
                    };
                    let write = self.declare_libc_fn(
                        "tyrus_writable_stream_write",
                        &[
                            pointer.into(),
                            pointer.into(),
                            self.usize_type().into(),
                            pointer.into(),
                        ],
                        Some(pointer.into()),
                    );
                    Ok(self
                        .builder
                        .build_call(
                            write,
                            &[
                                stream.into(),
                                boxed.into(),
                                bytes.into(),
                                drop_payload.as_global_value().as_pointer_value().into(),
                            ],
                            "stream.write",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                }
                ("ReadableStream", "close") | ("WritableStream", "close") if args.is_empty() => {
                    let symbol = if name == "ReadableStream" {
                        "tyrus_readable_stream_close"
                    } else {
                        "tyrus_writable_stream_close"
                    };
                    let close =
                        self.declare_libc_fn(symbol, &[pointer.into()], Some(pointer.into()));
                    Ok(self
                        .builder
                        .build_call(close, &[stream.into()], "stream.close")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                }
                ("DuplexStream", "close") | ("TransformStream", "close") if args.is_empty() => {
                    let symbol = if name == "DuplexStream" {
                        "tyrus_duplex_stream_close"
                    } else {
                        "tyrus_transform_stream_close"
                    };
                    let close =
                        self.declare_libc_fn(symbol, &[pointer.into()], Some(pointer.into()));
                    Ok(self
                        .builder
                        .build_call(close, &[stream.into()], "stream.close")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                }
                _ => Err(format!("error: unknown {name} method `{method}`")),
            }?;
            if receiver_is_owned {
                let symbol = if name == "ReadableStream" {
                    "tyrus_readable_stream_free"
                } else {
                    "tyrus_writable_stream_free"
                };
                let free = self.declare_libc_fn(symbol, &[pointer.into()], None);
                self.builder.build_call(free, &[stream.into()], "").unwrap();
            }
            Ok(result)
        })())
    }

    fn owned_stream_capability_expression(&self, expression: &Expr) -> bool {
        match expression.kind() {
            ExprKind::FieldAccess { object, field } => {
                let Some(object_type) = self.expr_type_hint(object) else {
                    return false;
                };
                matches!(
                    transparent_codegen_type(&object_type),
                    Type::Apply { name, args }
                        if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                            && args.len() == 2
                            && matches!(field.as_str(), "readable" | "writable")
                ) || matches!(
                    transparent_codegen_type(&object_type),
                    Type::Named(name)
                        if name == "ChildProcess"
                            && matches!(field.as_str(), "stdin" | "stdout" | "stderr")
                )
            }
            ExprKind::FnCall { callee, .. } => matches!(
                callee.as_str(),
                "__tyrus_fs_readFileStream" | "__tyrus_fs_writeFileStream"
            ),
            _ => false,
        }
    }

    pub(super) fn emit_mutex_instance_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let object_type = self
            .expr_type_hint(object)
            .map(|ty| self.resolve_type(&ty))?;
        let Type::Apply {
            name,
            args: mutex_args,
        } = object_type
        else {
            return None;
        };
        if name != "Mutex" || mutex_args.len() != 1 {
            return None;
        }
        if !matches!(method, "lock" | "tryLock") {
            return Some(Err(format!("error: unknown Mutex method `{method}`")));
        }
        if !args.is_empty() {
            return Some(Err(format!(
                "error: `Mutex.{method}` expects 0 arguments, found {}",
                args.len()
            )));
        }
        Some((|| {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let mutex = self.emit_expr(object)?.into_pointer_value();
            match method {
                "lock" => {
                    // `tyrus_mutex_lock` already returns a `*mut TyrusPromise`
                    // synchronously, the same shape `Receiver.recv` returns
                    // above, so the surrounding `await` handles the actual
                    // suspension; nothing extra is boxed here.
                    let lock = self.declare_libc_fn(
                        "tyrus_mutex_lock",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    Ok(self
                        .builder
                        .build_call(lock, &[mutex.into()], "mutex.lock")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                }
                _ => {
                    // `tyrus_mutex_try_lock` hands back `null` (lock held
                    // elsewhere) or the acquired guard's own pointer. That is
                    // *not* an `Optional<MutexGuard<T>>`, this comment used to
                    // claim it was, and the claim cost a segfault: a `T?` here
                    // is a heap box holding the payload, so the bare pointer
                    // has to be wrapped before anything treats it as optional.
                    // `Receiver.tryRecv` genuinely does reuse `T?`'s shape,
                    // because the payload it hands back is already boxed by
                    // `send`; that is the difference this once conflated.
                    let try_lock = self.declare_libc_fn(
                        "tyrus_mutex_try_lock",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    let acquired = self
                        .builder
                        .build_call(try_lock, &[mutex.into()], "mutex.try_lock")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    let guard = Type::Apply {
                        name: "MutexGuard".to_string(),
                        args: mutex_args.clone(),
                    };
                    self.emit_optional_pointer_box(acquired, &guard)
                }
            }
        })())
    }

    pub(super) fn emit_rwlock_instance_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let object_type = self
            .expr_type_hint(object)
            .map(|ty| self.resolve_type(&ty))?;
        let Type::Apply {
            name,
            args: rwlock_args,
        } = object_type
        else {
            return None;
        };
        if name != "RwLock" || rwlock_args.len() != 1 {
            return None;
        }
        if !matches!(method, "read" | "write" | "tryRead" | "tryWrite") {
            return Some(Err(format!("error: unknown RwLock method `{method}`")));
        }
        if !args.is_empty() {
            return Some(Err(format!(
                "error: `RwLock.{method}` expects 0 arguments, found {}",
                args.len()
            )));
        }
        Some((|| {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let rwlock = self.emit_expr(object)?.into_pointer_value();
            match method {
                "read" => {
                    // `tyrus_rwlock_read` already returns a `*mut TyrusPromise`
                    // synchronously, the same shape `Mutex.lock` returns.
                    let read = self.declare_libc_fn(
                        "tyrus_rwlock_read",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    Ok(self
                        .builder
                        .build_call(read, &[rwlock.into()], "rwlock.read")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                }
                "write" => {
                    let write = self.declare_libc_fn(
                        "tyrus_rwlock_write",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    Ok(self
                        .builder
                        .build_call(write, &[rwlock.into()], "rwlock.write")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                }
                "tryRead" => {
                    // Never waits: hands back `null` or the acquired guard's
                    // own pointer, the `Optional<RwReadGuard<T>>`
                    // representation directly, the same way `Mutex.tryLock`
                    // reuses `T?`'s shape.
                    let try_read = self.declare_libc_fn(
                        "tyrus_rwlock_try_read",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    let acquired = self
                        .builder
                        .build_call(try_read, &[rwlock.into()], "rwlock.try_read")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    let guard = Type::Apply {
                        name: "RwReadGuard".to_string(),
                        args: rwlock_args.clone(),
                    };
                    self.emit_optional_pointer_box(acquired, &guard)
                }
                _ => {
                    let try_write = self.declare_libc_fn(
                        "tyrus_rwlock_try_write",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    let acquired = self
                        .builder
                        .build_call(try_write, &[rwlock.into()], "rwlock.try_write")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    let guard = Type::Apply {
                        name: "RwWriteGuard".to_string(),
                        args: rwlock_args.clone(),
                    };
                    self.emit_optional_pointer_box(acquired, &guard)
                }
            }
        })())
    }

    pub(super) fn emit_semaphore_instance_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let object_type = self
            .expr_type_hint(object)
            .map(|ty| self.resolve_type(&ty))?;
        let Type::Named(name) = object_type else {
            return None;
        };
        if name != "Semaphore" {
            return None;
        }
        if !matches!(method, "acquire" | "tryAcquire") {
            return Some(Err(format!("error: unknown Semaphore method `{method}`")));
        }
        if !args.is_empty() {
            return Some(Err(format!(
                "error: `Semaphore.{method}` expects 0 arguments, found {}",
                args.len()
            )));
        }
        Some((|| {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let semaphore = self.emit_expr(object)?.into_pointer_value();
            match method {
                "acquire" => {
                    // `tyrus_semaphore_acquire` already returns a `*mut
                    // TyrusPromise` synchronously, the same shape `Mutex.lock`
                    // returns.
                    let acquire = self.declare_libc_fn(
                        "tyrus_semaphore_acquire",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    Ok(self
                        .builder
                        .build_call(acquire, &[semaphore.into()], "semaphore.acquire")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                }
                _ => {
                    // Never waits: the runtime hands back `null` or the
                    // acquired permit's own pointer. A present `T?` is a box
                    // containing that pointer, so wrap the result just like
                    // `Mutex.tryLock` and the `RwLock` try methods do.
                    let try_acquire = self.declare_libc_fn(
                        "tyrus_semaphore_try_acquire",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    let acquired = self
                        .builder
                        .build_call(try_acquire, &[semaphore.into()], "semaphore.try_acquire")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    self.emit_optional_pointer_box(
                        acquired,
                        &Type::Named("SemaphorePermit".to_string()),
                    )
                }
            }
        })())
    }

    pub(super) fn emit_expr(&mut self, expr: &Expr) -> Result<BasicValueEnum<'ctx>, String> {
        if let Some((slot, ty)) = self
            .async_await_values
            .last()
            .and_then(|values| values.get(&expr.span))
            .cloned()
        {
            return self
                .builder
                .build_load(self.llvm_type(&ty), slot, "async.continuation.value")
                .map_err(|error| error.to_string());
        }
        if matches!(
            expr.kind(),
            ExprKind::FnCall { .. }
                | ExprKind::MethodCall { .. }
                | ExprKind::OptionalMethodCall { .. }
                | ExprKind::CallValue { .. }
        ) {
            if let Some(function) = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
            {
                self.emit_async_throw_region_marker(expr.span, function);
            }
        }
        // `styleText(...)` in any of its syntaxes lowers to `tyrus_style(open,
        // text, close)` with the ANSI sequences resolved at compile time.
        // Both this and `figlet` below hand back a fresh, unconditionally
        // owned string, nothing ever claimed either, since they return here
        // before reaching the ordinary method-call registration path every
        // other allocating call goes through.
        if let Some(styled) = self.emit_style_text(expr) {
            let styled = styled?;
            self.record_owned_native_result(styled, Type::Str);
            return Ok(styled);
        }
        // `figlet(text, "font"?)` lowers to `tyrus_figlet(text, font)`.
        if let Some(rendered) = self.emit_figlet(expr) {
            let rendered = rendered?;
            self.record_owned_native_result(rendered, Type::Str);
            return Ok(rendered);
        }
        match expr {
            Expr {
                kind: ExprKind::Comptime(inner),
                ..
            } => self.emit_expr(inner),
            Expr {
                kind: ExprKind::Try(inner),
                ..
            } => {
                let source_ty = self
                    .expr_type_hint(inner)
                    .map(|ty| self.resolve_type(&ty))
                    .ok_or("error: cannot determine the type propagated by `?`")?;
                let Type::Result { success, error } = source_ty.clone() else {
                    return Err("error: `?` requires a Result value".to_string());
                };
                let variants = vec![success.as_ref().clone(), error.as_ref().clone()];
                let value = self.emit_expr(inner)?;
                let result_struct = value.into_struct_value();
                let tag = self
                    .builder
                    .build_extract_value(result_struct, 0, "result.tag")
                    .map_err(|error| error.to_string())?
                    .into_int_value();
                let current_fn = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .ok_or("internal: `?` outside a function")?;
                let success_block = self
                    .context
                    .append_basic_block(current_fn, "result.success");
                let error_block = self.context.append_basic_block(current_fn, "result.error");
                let is_success = self
                    .builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        tag,
                        self.context.i8_type().const_zero(),
                        "result.is_success",
                    )
                    .map_err(|error| error.to_string())?;
                self.builder
                    .build_conditional_branch(is_success, success_block, error_block)
                    .map_err(|error| error.to_string())?;
                self.builder.position_at_end(error_block);
                self.emit_deferred_finalizers_since(
                    current_fn,
                    0,
                    ScopeExitReason::TryPropagation,
                )?;
                self.emit_pending_finally(current_fn, false, None)?;
                if self.current_block_terminated() {
                    self.builder.position_at_end(success_block);
                    let slot =
                        self.native_value_slot(self.llvm_type(&source_ty), value, "result.try")?;
                    return self.load_union_payload(
                        &variants,
                        slot,
                        &success,
                        "result.success.value",
                    );
                }
                self.emit_pending_validation_cleanups(None);
                self.emit_owned_closure_cleanups(None)?;
                self.builder
                    .build_return(Some(&result_struct))
                    .map_err(|error| error.to_string())?;
                self.builder.position_at_end(success_block);
                let slot =
                    self.native_value_slot(self.llvm_type(&source_ty), value, "result.try")?;
                self.load_union_payload(&variants, slot, &success, "result.success.value")
            }
            // Calling the result of an expression. There is no symbol to look
            // up, so the callee is always a closure value and the call is
            // always indirect through its function pointer.
            Expr {
                kind: ExprKind::CallValue { callee, args, .. },
                ..
            } => {
                let callee_ty = self.expr_type_hint(callee).ok_or_else(|| {
                    "error: cannot determine the type of the called expression".to_string()
                })?;
                let Type::Function { params, ret } = self.resolve_type(&callee_ty) else {
                    return Err(format!("error: `{callee_ty}` is not callable"));
                };
                let closure = self.emit_expr(callee)?.into_struct_value();
                let pointer = self
                    .builder
                    .build_extract_value(closure, 0, "call_value_function")
                    .unwrap()
                    .into_pointer_value();
                let environment = self
                    .builder
                    .build_extract_value(closure, 1, "call_value_environment")
                    .unwrap();
                let mut call_args = vec![environment.into()];
                let mut closure_temporaries: Vec<BasicValueEnum<'ctx>> = Vec::new();
                // The called expression itself may be a temporary, `wrap()()`
                // calls a closure the call just produced, with a reference no
                // binding will release.
                if matches!(
                    callee.kind(),
                    ExprKind::ArrowFn { .. }
                        | ExprKind::FnCall { .. }
                        | ExprKind::MethodCall { .. }
                        | ExprKind::CallValue { .. }
                ) {
                    closure_temporaries.push(closure.into());
                }
                for (arg, param) in args.iter().zip(params.iter()) {
                    let value = self.emit_expr_as(arg, param)?;
                    if self.is_temporary_closure_argument(arg, param) {
                        closure_temporaries.push(value);
                    }
                    call_args.push(value.into());
                }
                let call = self
                    .builder
                    .build_indirect_call(
                        self.llvm_closure_fn_type(&params, &ret),
                        pointer,
                        &call_args,
                        "call_value",
                    )
                    .unwrap();
                let result = call
                    .try_as_basic_value()
                    .basic()
                    .unwrap_or_else(|| self.context.i32_type().const_int(0, false).into());
                for temporary in closure_temporaries {
                    self.emit_closure_release(temporary)?;
                }
                Ok(result)
            }
            // Without an expected type an integer literal takes the narrowest
            // type that holds it. Always emitting `i32` truncated any literal
            // outside its range (`console.log(9999999999)` printed 1410065407).
            Expr {
                kind: ExprKind::IntLit(n),
                ..
            } => self.emit_expr_as(expr, &int_literal_type(*n)),
            Expr {
                kind: ExprKind::UIntLit(n),
                ..
            } => Ok(self.const_u128_value(*n).into()),
            Expr {
                kind: ExprKind::FloatLit(f),
                ..
            } => Ok(const_float_literal(self.context.f64_type(), f).into()),
            Expr {
                kind: ExprKind::DecimalLit(value),
                ..
            } => {
                let (coefficient, exponent) = codegen_decimal_literal(value.text())?;
                let ty = self.llvm_type(&Type::Decimal).into_struct_type();
                Ok(ty
                    .const_named_struct(&[
                        self.const_i128_value(coefficient).into(),
                        self.context
                            .i32_type()
                            .const_int(exponent as u64, true)
                            .into(),
                    ])
                    .into())
            }
            Expr {
                kind: ExprKind::BoolLit(b),
                ..
            } => Ok(self.context.bool_type().const_int(*b as u64, false).into()),
            Expr {
                kind: ExprKind::Null | ExprKind::None,
                ..
            } => {
                // Null as a null i8 pointer
                let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
                Ok(ptr_ty.const_null().into())
            }
            Expr {
                kind: ExprKind::Typeof(inner),
                ..
            } => {
                // Check if the argument is a union variable with a concrete (narrowed) type
                if let ExprKind::Ident(name) = inner.as_ref().kind() {
                    if let Some((ptr, declared_ty)) = self.load_var(name) {
                        if let Type::Union(ref variants) =
                            transparent_codegen_type(&declared_ty).clone()
                        {
                            if let Some(concrete) = self.load_concrete_type(name) {
                                // Compile-time known concrete type, return string directly
                                let s = Codegen::type_string_for_variant(&concrete);
                                let global =
                                    self.const_string_abi(&s, "typeof").into_struct_value();
                                return Ok(global.into());
                            }
                            // Runtime, emit tag dispatch
                            let fn_val = self
                                .builder
                                .get_insert_block()
                                .and_then(|b| b.get_parent())
                                .ok_or("internal: typeof outside function")?;
                            return self.emit_union_typeof(ptr, variants, fn_val);
                        }
                    }
                }
                let hint = self.expr_type_hint(inner);
                let type_str = if let Some(ty) = hint {
                    Self::type_string_for_variant(&ty)
                } else {
                    self.emit_expr(inner)?;
                    "unknown".to_string()
                };
                let global = self
                    .const_string_abi(&type_str, "typeof")
                    .into_struct_value();
                Ok(global.into())
            }
            Expr {
                kind: ExprKind::ObjectLit(_),
                ..
            } => Err("error: object literal requires an expected interface type".to_string()),
            Expr {
                kind: ExprKind::ObjectUpdate { base, fields },
                ..
            } => self.emit_object_update(base, fields),
            Expr {
                kind: ExprKind::ArrayLit(values),
                ..
            } => {
                let element = self.infer_array_literal_type(values).ok_or_else(|| {
                    "error: empty array requires an explicit element type".to_string()
                })?;
                self.emit_array_literal(values, &element)
            }
            Expr {
                kind: ExprKind::ArrayRepeat { value, count },
                ..
            } => {
                let element = self.expr_type_hint(value).ok_or_else(|| {
                    "error: cannot infer element type for array repeat".to_string()
                })?;
                self.emit_array_repeat_literal(value, count, &element)
            }
            Expr {
                kind: ExprKind::FieldAccess { object, field },
                ..
            } => {
                if self.is_process_env(object) {
                    let ty = self.env_declared_type(field).ok_or_else(|| {
                        format!("internal: env variable `{field}` missing from the env schema")
                    })?;
                    let value = self.emit_env_get(field, &ty)?;
                    if matches!(self.resolve_type(&ty), Type::Str) {
                        self.record_owned_native_result(value, Type::Str);
                    }
                    return Ok(value);
                }
                if field == "argv" && self.is_process_namespace(object) {
                    return self.emit_process_argv();
                }
                if field == "pid" && self.is_process_namespace(object) {
                    return self.emit_process_pid();
                }
                if field == "ppid" && self.is_process_namespace(object) {
                    return self.emit_process_ppid();
                }
                if let ExprKind::Ident(type_name) = object.as_ref().kind() {
                    if let Some(value) = self.emit_numeric_constant(type_name, field) {
                        return Ok(value);
                    }
                    // Enum member: lower to the member's resolved literal value.
                    if let Some(enum_info) = self.enums.get(type_name) {
                        if let Some((_, value)) =
                            enum_info.members.iter().find(|(member, _)| member == field)
                        {
                            if enum_info.is_algebraic {
                                // Algebraic enum: create a tagged union value.
                                let enum_info = enum_info.clone();
                                return self.emit_enum_variant(type_name, field, &enum_info);
                            }
                            let value = value.clone();
                            let repr = enum_info.repr.clone();
                            return self.emit_expr_as(&value, &repr);
                        }
                    }
                }
                if let Some(Type::Named(namespace)) = self.expr_type_hint(object) {
                    if let Some(value) =
                        tyrus_core::crypto::crypto_namespace_constant(&namespace, field)
                    {
                        return Ok(self.const_string_named(value, "crypto.constant").into());
                    }
                }
                let object_type = self.expr_type_hint(object).ok_or_else(|| {
                    format!("error: cannot infer object type for field `{field}`")
                })?;
                // A tuple's length is fixed by its type, so it folds to a
                // constant instead of being read out of a header at runtime.
                if let Type::Tuple(elements) = transparent_codegen_type(&object_type) {
                    if field == "length" {
                        return Ok(self
                            .usize_type()
                            .const_int(elements.len() as u64, false)
                            .into());
                    }
                }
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
                // A payload-free union answers a member access as the type its
                // literals belong to: the tag picks which constant, and from
                // there it is an ordinary `string`.
                if let Some((variants, underlying)) =
                    self.payload_free_union_underlying(&object_type)
                {
                    if matches!(underlying, Type::Str) && field == "length" {
                        let union_value = self.emit_expr(object)?;
                        let text =
                            self.emit_union_underlying_value(union_value, &variants, "union.text")?;
                        return Ok(self.string_char_len(text.into_struct_value())?.into());
                    }
                }
                if matches!(transparent_codegen_type(&object_type), Type::Str) && field == "length"
                {
                    let s = self.emit_expr(object)?.into_struct_value();
                    // Code points, not UTF-8 bytes: `length` has to agree with
                    // the unit every string index uses, so that
                    // `s.charAt(s.length - 1)` is the last character.
                    //
                    // This is the whole point of the representation: the count
                    // is a field of the value, so `length` is a shift of a
                    // register. It used to be a call into the runtime that
                    // walked the entire string decoding UTF-8, every read,
                    // every loop iteration, on a length that never changed.
                    return Ok(self.string_char_len(s)?.into());
                }
                if matches!(transparent_codegen_type(&object_type), Type::Regex) {
                    return self.emit_regex_field_access(object, field);
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "ChildProcess")
                {
                    let child = self.emit_expr(object)?.into_pointer_value();
                    let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                    let (symbol, result_type, stream_type) = match field.as_str() {
                        "pid" => (
                            "tyrus_child_process_pid",
                            self.context.i32_type().into(),
                            None,
                        ),
                        "stdin" => (
                            "tyrus_child_process_stdin",
                            pointer.into(),
                            Some(Type::Apply {
                                name: "WritableStream".to_string(),
                                args: vec![Type::Array(Box::new(Type::U8))],
                            }),
                        ),
                        "stdout" => (
                            "tyrus_child_process_stdout",
                            pointer.into(),
                            Some(Type::Apply {
                                name: "ReadableStream".to_string(),
                                args: vec![Type::Array(Box::new(Type::U8))],
                            }),
                        ),
                        "stderr" => (
                            "tyrus_child_process_stderr",
                            pointer.into(),
                            Some(Type::Apply {
                                name: "ReadableStream".to_string(),
                                args: vec![Type::Array(Box::new(Type::U8))],
                            }),
                        ),
                        _ => {
                            return Err(format!("error: unsupported ChildProcess field `{field}`"));
                        }
                    };
                    let accessor =
                        self.declare_libc_fn(symbol, &[pointer.into()], Some(result_type));
                    let value = self
                        .builder
                        .build_call(accessor, &[child.into()], "process.field")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or_else(|| {
                            format!("internal: ChildProcess field `{field}` did not return a value")
                        })?;
                    if let Some(stream_type) = stream_type {
                        self.record_owned_native_result(value, stream_type);
                    }
                    return Ok(value);
                }
                if let Type::Apply { name, args } = transparent_codegen_type(&object_type) {
                    if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                        && args.len() == 2
                        && matches!(field.as_str(), "readable" | "writable")
                    {
                        let stream = self.emit_expr(object)?.into_pointer_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let symbol = match (name.as_str(), field.as_str()) {
                            ("DuplexStream", "readable") => "tyrus_duplex_stream_readable",
                            ("DuplexStream", "writable") => "tyrus_duplex_stream_writable",
                            ("TransformStream", "readable") => "tyrus_transform_stream_readable",
                            ("TransformStream", "writable") => "tyrus_transform_stream_writable",
                            _ => unreachable!(),
                        };
                        let accessor =
                            self.declare_libc_fn(symbol, &[pointer.into()], Some(pointer.into()));
                        let value = self
                            .builder
                            .build_call(accessor, &[stream.into()], "stream.capability")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        let payload = match (name.as_str(), field.as_str()) {
                            ("DuplexStream", "readable") => args[0].clone(),
                            ("DuplexStream", "writable") => args[1].clone(),
                            ("TransformStream", "readable") => args[1].clone(),
                            ("TransformStream", "writable") => args[0].clone(),
                            _ => unreachable!(),
                        };
                        let capability = Type::Apply {
                            name: if field == "readable" {
                                "ReadableStream".to_string()
                            } else {
                                "WritableStream".to_string()
                            },
                            args: vec![payload],
                        };
                        self.record_owned_native_result(value, capability);
                        return Ok(value);
                    }
                    if name == "MutexGuard" && args.len() == 1 && field == "value" {
                        let payload_ty = self.resolve_type(&args[0]);
                        let guard = self.emit_expr(object)?.into_pointer_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let storage_fn = self.declare_libc_fn(
                            "tyrus_mutex_guard_storage",
                            &[pointer.into()],
                            Some(pointer.into()),
                        );
                        let storage = self
                            .builder
                            .build_call(storage_fn, &[guard.into()], "mutex.guard.storage")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap()
                            .into_pointer_value();
                        return self
                            .builder
                            .build_load(self.llvm_type(&payload_ty), storage, "mutex.guard.value")
                            .map_err(|error| error.to_string());
                    }
                    if matches!(name.as_str(), "RwReadGuard" | "RwWriteGuard")
                        && args.len() == 1
                        && field == "value"
                    {
                        let payload_ty = self.resolve_type(&args[0]);
                        let guard = self.emit_expr(object)?.into_pointer_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let storage_symbol = if name == "RwReadGuard" {
                            "tyrus_rwlock_read_guard_storage"
                        } else {
                            "tyrus_rwlock_write_guard_storage"
                        };
                        let storage_fn = self.declare_libc_fn(
                            storage_symbol,
                            &[pointer.into()],
                            Some(pointer.into()),
                        );
                        let storage = self
                            .builder
                            .build_call(storage_fn, &[guard.into()], "rwlock.guard.storage")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap()
                            .into_pointer_value();
                        return self
                            .builder
                            .build_load(self.llvm_type(&payload_ty), storage, "rwlock.guard.value")
                            .map_err(|error| error.to_string());
                    }
                }
                if matches!(transparent_codegen_type(&object_type), Type::Map(_, _))
                    && field == "size"
                {
                    return self.emit_map_size(object);
                }
                if matches!(
                    transparent_codegen_type(&object_type),
                    Type::Set(_) | Type::BinaryHeap(_) | Type::BinomialHeap(_) | Type::UnionFind(_)
                ) && field == "size"
                {
                    return self.emit_set_size(object);
                }
                let extracted = match transparent_codegen_type(&object_type) {
                    Type::Named(name) => {
                        let index = self
                            .interfaces
                            .get(name)
                            .and_then(|fields| {
                                fields.iter().position(|candidate| candidate.name == *field)
                            })
                            .ok_or_else(|| {
                                format!("error: interface `{name}` has no field `{field}`")
                            })?;
                        let value = self.emit_expr(object)?.into_struct_value();
                        self.builder
                            .build_extract_value(value, index as u32, field)
                            .map_err(|error| error.to_string())
                    }
                    Type::Object(_) => {
                        let index = self
                            .struct_field_index(&object_type, field)
                            .ok_or_else(|| format!("error: object has no field `{field}`"))?;
                        let value = self.emit_expr(object)?.into_struct_value();
                        self.builder
                            .build_extract_value(value, index, field)
                            .map_err(|error| error.to_string())
                    }
                    Type::Union(variants) => {
                        let variants = variants.clone();
                        let union_value = self.emit_expr(object)?;
                        let union_ptr = self
                            .entry_alloca(self.union_llvm_type(&variants), "union.field.source")?;
                        self.builder
                            .build_store(union_ptr, union_value)
                            .map_err(|error| error.to_string())?;
                        self.emit_union_common_field(&variants, union_ptr, field)
                    }
                    _ => Err("error: field access requires an object value".to_string()),
                }?;
                self.emit_narrowed_field_payload(expr, &object_type, field, extracted)
            }
            Expr {
                kind: ExprKind::IndexAccess { object, index },
                ..
            } => {
                let object_type = self
                    .expr_type_hint(object)
                    .ok_or_else(|| "error: cannot infer indexed value type".to_string())?;
                // `row["name"]` on a struct is `row.name`: the type checker
                // already resolved it as a field, so this emits the same fixed
                // offset the dot form does rather than any kind of lookup.
                if let ExprKind::StrLit(field) = index.kind() {
                    if let Some(index) = self.struct_field_index(&object_type, field) {
                        let value = self.emit_expr(object)?.into_struct_value();
                        return self
                            .builder
                            .build_extract_value(value, index, field)
                            .map_err(|error| error.to_string());
                    }
                }
                // `m[k]` on a dynamic map returns `V?` (the key may be absent).
                if let Type::Map(key_ty, value_ty) = transparent_codegen_type(&object_type) {
                    let key_ty = key_ty.as_ref().clone();
                    let value_ty = value_ty.as_ref().clone();
                    let result = self.emit_map_get(object, index, &key_ty)?;
                    // Mirrors `.get()`'s own registration (`methods.rs`),
                    // `m[k]` is sugar for the same runtime call and boxes a
                    // fresh `V?` exactly the same way, but reaching it
                    // through indexing instead of a method call skipped that
                    // registration entirely.
                    self.record_owned_native_result_with(
                        result,
                        Type::Optional(Box::new(value_ty)),
                        crate::ReleasePlan::Deep,
                    );
                    return Ok(result);
                }
                if let Type::Tuple(elements) = transparent_codegen_type(&object_type) {
                    let Expr {
                        kind: ExprKind::IntLit(index),
                        ..
                    } = index.as_ref()
                    else {
                        return Err("error: tuple index must be an integer literal".to_string());
                    };
                    let index = usize::try_from(*index)
                        .map_err(|_| "error: tuple index out of bounds".to_string())?;
                    if index >= elements.len() {
                        return Err("error: tuple index out of bounds".to_string());
                    }
                    let value = self.emit_expr(object)?.into_struct_value();
                    return self
                        .builder
                        .build_extract_value(value, index as u32, "tuple_index")
                        .map_err(|error| error.to_string());
                }
                self.emit_array_index(object, index)
            }

            Expr {
                kind: ExprKind::StrLit(s),
                ..
            } => {
                let global = self.const_string_abi(s, "str").into_struct_value();
                Ok(global.into())
            }

            Expr {
                kind: ExprKind::RegexLit { pattern, flags },
                ..
            } => {
                let pattern = tyrus_core::validators::regex_runtime_pattern(pattern, flags)?;
                let global = self.const_string_abi(&pattern, "regex").into_struct_value();
                Ok(global.into())
            }

            Expr {
                kind: ExprKind::NewSet { ty, initial },
                ..
            } => {
                let element = ty
                    .clone()
                    .or_else(|| self.new_set_element_type(initial.as_deref()))
                    .ok_or_else(|| "error: cannot infer Set element type".to_string())?;
                let set = self.emit_new_set(&element, initial.as_deref())?;
                // The set owns a native hash table, released when the binding
                // holding it goes out of scope.
                self.record_owned_native_result(set, Type::Set(Box::new(element)));
                Ok(set)
            }
            Expr {
                kind:
                    ExprKind::NewMap {
                        key,
                        value,
                        initial,
                    },
                ..
            } => {
                let (key, value) = match (key, value) {
                    (Some(key), Some(value)) => (key.clone(), value.clone()),
                    _ => self
                        .new_map_entry_types(initial.as_deref())
                        .ok_or_else(|| "error: cannot infer Map types".to_string())?,
                };
                let map = self.emit_new_map(&key, &value, initial.as_deref())?;
                self.record_owned_native_result(map, Type::Map(Box::new(key), Box::new(value)));
                Ok(map)
            }

            Expr {
                kind: ExprKind::TemplateLit(parts),
                ..
            } => self.emit_template_literal(parts),

            Expr {
                kind: ExprKind::Ident(name),
                ..
            } => {
                let Some((ptr, ty)) = self.load_var(name) else {
                    // A named function used as a value (not a direct call) becomes
                    // a first-class closure. Top-level `const f = (…) => …` parses
                    // to a named function, so this is the common case.
                    if let Some(result) = self.materialize_function_value(name) {
                        return result;
                    }
                    // Native constants exported by `tyrus:*` modules (e.g.
                    // `os.EOL`) resolve directly to a value here, rather than
                    // through the `FnCall` dispatch above, they are plain
                    // identifiers, never called.
                    if let Some(result) = self.emit_native_constant(name) {
                        return Ok(result);
                    }
                    // Crypto namespace identifiers are resolved by name.
                    // Create a dummy global on first use (program.imports is
                    // empty in the codegen, so they're not registered there).
                    if let Some(ty) = match name.as_str() {
                        "digest" => Some(Type::Named("DigestNamespace".to_string())),
                        "hmac" => Some(Type::Named("HmacNamespace".to_string())),
                        "cipher" => Some(Type::Named("CipherNamespace".to_string())),
                        "rand" => Some(Type::Named("RandNamespace".to_string())),
                        "argon2" => Some(Type::Named("Argon2Namespace".to_string())),
                        "jwt" => Some(Type::Named("JwtNamespace".to_string())),
                        _ => None,
                    } {
                        let llvm_ty = self.llvm_type(&ty);
                        let global =
                            self.module
                                .add_global(llvm_ty, None, &format!("__tyrus_ns_{name}"));
                        global.set_initializer(&llvm_ty.const_zero());
                        self.store_var(name, global.as_pointer_value(), ty);
                        let val = self
                            .builder
                            .build_load(llvm_ty, global.as_pointer_value(), name)
                            .unwrap();
                        return Ok(val);
                    }
                    return Err(format!("internal: `{name}` not in codegen scope"));
                };
                let resolved_ty = transparent_codegen_type(&ty);
                if let Type::Optional(inner) = &ty {
                    if let Some(concrete) = self.load_concrete_type(name) {
                        if transparent_codegen_type(&concrete) == transparent_codegen_type(inner) {
                            let optional_ptr = self
                                .builder
                                .build_load(self.llvm_type(&ty), ptr, name)
                                .unwrap()
                                .into_pointer_value();
                            let value = self
                                .builder
                                .build_load(self.llvm_type(inner), optional_ptr, name)
                                .unwrap();
                            return Ok(value);
                        }
                    }
                }
                if let Some(value) = self.load_narrowed_variant(name, ptr, resolved_ty) {
                    return value;
                }
                let llvm_ty = self.llvm_type(&ty);
                let val = self.builder.build_load(llvm_ty, ptr, name).unwrap();
                Ok(val)
            }

            Expr {
                kind: ExprKind::BinOp { op, left, right },
                ..
            } => self.emit_binop(op, left, right),
            Expr {
                kind: ExprKind::ChainedComparison { terms, ops },
                ..
            } => self.emit_chained_comparison(terms, ops),
            Expr {
                kind: ExprKind::Pipeline { left, right },
                ..
            } => {
                if tyrus_core::ast::contains_outer_topic(right) {
                    let value = self.emit_expr(left)?;
                    let ty = self.expr_type_hint(left).unwrap_or(Type::Unknown);
                    self.topic_values.push((value, ty));
                    let result = self.emit_expr(right);
                    self.topic_values.pop();
                    result
                } else {
                    let call = tyrus_core::ast::desugar_pipeline(left, right).ok_or_else(|| {
                        "error: the right side of `|>` must be a function or contain `%`"
                            .to_string()
                    })?;
                    self.emit_expr(&call)
                }
            }
            Expr {
                kind: ExprKind::Topic,
                ..
            } => self
                .topic_values
                .last()
                .map(|(value, _)| *value)
                .ok_or_else(|| "error: `%` can only be used on the right side of `|>`".to_string()),

            Expr {
                kind: ExprKind::Not(inner),
                ..
            } => {
                // `!opt` tests absence, so the operand lowers through the shared
                // truthiness helper (optional → present check) before negation.
                let bool_val = self.emit_condition_value(inner)?;
                let result = self.builder.build_not(bool_val, "not").unwrap();
                Ok(result.into())
            }

            Expr {
                kind: ExprKind::Neg(inner),
                ..
            } => {
                let val = self.emit_expr(inner)?;
                if val.is_int_value() {
                    let int_val = val.into_int_value();
                    let ty = int_val.get_type();
                    let zero = ty.const_int(0, false);
                    Ok(self
                        .builder
                        .build_int_sub(zero, int_val, "neg")
                        .unwrap()
                        .into())
                } else if val.is_float_value() {
                    let float_val = val.into_float_value();
                    let ty = float_val.get_type();
                    let neg_zero = ty.const_float(-0.0);
                    Ok(self
                        .builder
                        .build_float_sub(neg_zero, float_val, "neg")
                        .unwrap()
                        .into())
                } else {
                    Err("unary `-` requires a numeric value".to_string())
                }
            }

            Expr {
                kind: ExprKind::BitNot(inner),
                ..
            } => {
                let val = self.emit_expr(inner)?;
                if val.is_int_value() {
                    let int_val = val.into_int_value();
                    let ty = int_val.get_type();
                    let all_ones = ty.const_int(!0, false);
                    Ok(self
                        .builder
                        .build_xor(int_val, all_ones, "bitnot")
                        .unwrap()
                        .into())
                } else {
                    Err("unary `~` requires an integer value".to_string())
                }
            }

            // Borrowing a part evaluates the part: a reference is transparent
            // in the generated code, so `&order.items` is the field's value and
            // the borrow checker is what makes that sound.
            Expr {
                kind:
                    ExprKind::Borrow {
                        place: Some(place), ..
                    },
                ..
            } => self.emit_expr(place),
            Expr {
                kind: ExprKind::Borrow { name, .. },
                ..
            } => {
                // A borrow compiles to a pointer load, same as an Ident load
                // The distinction matters only to the borrow checker.
                let (ptr, ty) = self
                    .load_var(name)
                    .ok_or_else(|| format!("internal: `{name}` not in codegen scope"))?;
                let resolved_ty = transparent_codegen_type(&ty);
                if let Some(value) = self.load_narrowed_variant(name, ptr, resolved_ty) {
                    return value;
                }
                let llvm_ty = self.llvm_type(&ty);
                let val = self.builder.build_load(llvm_ty, ptr, name).unwrap();
                Ok(val)
            }

            Expr {
                kind: ExprKind::Await(_),
                span,
            } => {
                let (slot, ty) = self
                    .async_await_values
                    .last()
                    .and_then(|values| values.get(span))
                    .cloned()
                    .ok_or_else(|| {
                        format!(
                            "await codegen is not implemented for continuation value at {}..{} in block {:?}",
                            span.start,
                            span.end,
                            self.builder
                                .get_insert_block()
                                .and_then(|block| block.get_name().to_str().ok().map(str::to_string))
                        )
                    })?;
                self.builder
                    .build_load(self.llvm_type(&ty), slot, "async.await.value")
                    .map_err(|error| error.to_string())
            }

            Expr {
                kind: ExprKind::Unwrap(inner),
                ..
            } => {
                let Type::Optional(value_type) = self
                    .expr_type_hint(inner)
                    .ok_or("error: cannot infer optional value type")?
                else {
                    return Err("error: cannot unwrap a non-optional value".to_string());
                };
                let pointer = self.emit_expr(inner)?.into_pointer_value();
                let function = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .ok_or("internal: unwrap expression outside function")?;
                let failure = self.context.append_basic_block(function, "unwrap.failure");
                let present = self.context.append_basic_block(function, "unwrap.present");
                let is_null = self
                    .builder
                    .build_is_null(pointer, "unwrap.is_null")
                    .unwrap();
                self.builder
                    .build_conditional_branch(is_null, failure, present)
                    .unwrap();

                self.builder.position_at_end(failure);
                self.emit_runtime_panic("tyrus runtime error: attempted to unwrap null");

                self.builder.position_at_end(present);
                self.builder
                    .build_load(self.llvm_type(&value_type), pointer, "optional_unwrap")
                    .map_err(|error| error.to_string())
            }

            Expr {
                kind:
                    ExprKind::FnCall {
                        callee,
                        type_args,
                        args,
                    },
                ..
            } => {
                match callee.as_str() {
                    // `tyrus:test` registration and `expect`: handled by the
                    // test module. The guard never fires for other callees.
                    callee_str if tyrus_core::test::is_test_target(callee_str) => {
                        if let Some(result) = self.emit_test_fn_call(callee_str, args)? {
                            return Ok(result);
                        }
                        return Err(format!(
                            "internal: `{callee_str}` is a test target but generated nothing"
                        ));
                    }
                    tyrus_core::memory::ZEROIZE_TARGET => return self.emit_memory_zeroize(args),
                    tyrus_core::memory::DROP_TARGET => return self.emit_memory_drop(args),
                    tyrus_core::memory::SWAP_TARGET => return self.emit_memory_swap(args),
                    tyrus_core::memory::REPLACE_TARGET => return self.emit_memory_replace(args),
                    tyrus_core::memory::SIZE_OF_TARGET => {
                        return self.emit_memory_layout_query(type_args, args, false);
                    }
                    tyrus_core::memory::ALIGN_OF_TARGET => {
                        return self.emit_memory_layout_query(type_args, args, true);
                    }
                    "__tyrus_process_exec" => return self.emit_process_exec(args),
                    "__tyrus_fs_readFileSync" => {
                        let result = self.emit_read_file_sync(args)?;
                        self.record_owned_native_result(result, Type::Str);
                        return Ok(result);
                    }
                    "__tyrus_fs_writeFileSync" => return self.emit_write_file_sync(args),
                    "__tyrus_fs_readFile" => {
                        let result = self.emit_fs_read_file(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_readFileStream" => {
                        return self.emit_fs_file_stream(args, true);
                    }
                    "__tyrus_fs_writeFile" => {
                        let result = self.emit_fs_write_file(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_writeFileStream" => {
                        return self.emit_fs_file_stream(args, false);
                    }
                    "__tyrus_fs_exists" => return self.emit_fs_exists(args),
                    "__tyrus_fs_appendFile" => {
                        let result = self.emit_fs_append_file(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_readdir" => {
                        let result = self.emit_fs_readdir(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_mkdir" => {
                        return self.emit_fs_mkdir(args);
                    }
                    "__tyrus_fs_rm" => {
                        return self.emit_fs_rm(args);
                    }
                    "__tyrus_fs_cp" => {
                        return self.emit_fs_cp(args);
                    }
                    "__tyrus_fs_mv" => {
                        return self.emit_fs_mv(args);
                    }
                    "__tyrus_fs_removeAll" => {
                        return self.emit_fs_remove_all(args);
                    }
                    "__tyrus_fs_stat" => {
                        let result = self.emit_fs_stat(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_metadata" => {
                        let result = self.emit_fs_metadata(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_disk_usage" => {
                        let result = self.emit_fs_disk_usage(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_mime" => {
                        let result = self.emit_fs_mime(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_chmod" => {
                        return self.emit_fs_chmod(args);
                    }
                    "__tyrus_fs_chown" => {
                        return self.emit_fs_chown(args);
                    }
                    "__tyrus_fs_readlink" => {
                        let result = self.emit_fs_readlink(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_symlink" => {
                        return self.emit_fs_symlink(args);
                    }
                    "__tyrus_fs_hard_link" => {
                        return self.emit_fs_hard_link(args);
                    }
                    "__tyrus_fs_canonicalize" => {
                        let result = self.emit_fs_canonicalize(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_glob" => {
                        let result = self.emit_fs_glob(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_search" => {
                        let result = self.emit_fs_search(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_diff" => {
                        let result = self.emit_fs_diff(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_atomic_write" => {
                        return self.emit_fs_atomic_write(args);
                    }
                    "__tyrus_fs_temp_dir" => {
                        let result = self.emit_fs_temp_dir(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_temp_file" => {
                        let result = self.emit_fs_temp_file(args)?;
                        return Ok(result);
                    }
                    "__tyrus_fs_watch" => {
                        let result = self.emit_fs_watch(args)?;
                        return Ok(result);
                    }
                    "__tyrus_task_isCancelled" => {
                        if !args.is_empty() {
                            return Err(format!(
                                "error: `isCancelled` expects 0 arguments, found {}",
                                args.len()
                            ));
                        }
                        let Some(result) = self.async_results.last().copied() else {
                            return Err(
                                "error: `isCancelled` can only be used inside an async function"
                                    .to_string(),
                            );
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let requested = self.declare_libc_fn(
                            "tyrus_promise_cancel_requested",
                            &[pointer.into()],
                            Some(self.context.i32_type().into()),
                        );
                        let state = self
                            .builder
                            .build_call(requested, &[result.into()], "tasks.is_cancelled")
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or("internal: cancel request query returned no value")?
                            .into_int_value();
                        return Ok(self
                            .builder
                            .build_int_compare(
                                inkwell::IntPredicate::NE,
                                state,
                                self.context.i32_type().const_zero(),
                                "tasks.cancelled_now",
                            )
                            .map_err(|error| error.to_string())?
                            .into());
                    }
                    "__tyrus_task_cancel" => {
                        if args.len() < 2 || args.len() > 3 {
                            return Err(format!(
                                "error: `cancel` expects 2 to 3 arguments, found {}",
                                args.len()
                            ));
                        }
                        let promise = self.emit_expr(&args[0])?.into_pointer_value();
                        let reason = self.emit_expr_as(&args[1], &Type::Str)?.into_struct_value();
                        let i64_type = self.context.i64_type();
                        // A negative deadline is "no deadline". The runtime has
                        // no way to spell an absent `u64` across the ABI, and a
                        // sentinel outside the range a caller can write is the
                        // convention every other optional count here uses.
                        let grace = match args.get(2) {
                            Some(grace) => self.emit_expr_as(grace, &Type::U64)?.into_int_value(),
                            None => i64_type.const_int(u64::MAX, false),
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let cancel = self.declare_libc_fn(
                            "tyrus_task_cancel",
                            &[pointer.into(), self.string_abi_type(), i64_type.into()],
                            Some(self.context.i32_type().into()),
                        );
                        let cancelled = self
                            .builder
                            .build_call(
                                cancel,
                                &[promise.into(), reason.into(), grace.into()],
                                "tasks.cancel",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap()
                            .into_int_value();
                        return Ok(self
                            .builder
                            .build_int_compare(
                                inkwell::IntPredicate::NE,
                                cancelled,
                                self.context.i32_type().const_zero(),
                                "tasks.cancelled",
                            )
                            .unwrap()
                            .into());
                    }
                    "__tyrus_task_sleep" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `sleep` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let milliseconds = self.emit_expr_as(&args[0], &Type::U64)?;
                        let sleep = self.declare_libc_fn(
                            "tyrus_sleep",
                            &[self.context.i64_type().into()],
                            None,
                        );
                        self.builder
                            .build_call(sleep, &[milliseconds.into()], "task.sleep")
                            .unwrap();
                        return Ok(self.context.i32_type().const_zero().into());
                    }
                    "__tyrus_task_sleepAsync" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `sleepAsync` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let milliseconds = self.emit_expr_as(&args[0], &Type::U64)?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let sleep = self.declare_libc_fn(
                            "tyrus_task_sleep_async",
                            &[self.context.i64_type().into()],
                            Some(pointer.into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(sleep, &[milliseconds.into()], "task.sleepAsync")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "__tyrus_task_spawn" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `spawn` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let task = &args[0];
                        // Mirrors `resolve_binding_type`'s arrow-fn special case:
                        // `expr_type_hint` never resolves a bare arrow-fn literal,
                        // so its signature has to be read off the syntax directly.
                        let task_type = match task.kind() {
                            ExprKind::ArrowFn {
                                params, ret_type, ..
                            } => self.resolve_type(&Type::Function {
                                params: params.iter().map(|p| p.ty.clone()).collect(),
                                ret: Box::new(ret_type.clone()),
                            }),
                            _ => self
                                .expr_type_hint(task)
                                .map(|ty| self.resolve_type(&ty))
                                .ok_or_else(|| {
                                    "error: cannot resolve the type of the task passed to `spawn`"
                                        .to_string()
                                })?,
                        };
                        let Type::Function { ret: task_ret, .. } = task_type else {
                            return Err(
                                "error: `spawn` expects an async function with no parameters"
                                    .to_string(),
                            );
                        };
                        // Calling an `async` function eagerly schedules it on the
                        // executor (see `tyrus_async_task_new`/`tyrus_async_task_
                        // schedule`), so invoking the task closure right here is
                        // enough to run it concurrently with the caller; `spawn`
                        // does not need its own runtime symbol, it just forwards
                        // the `Promise<T>` the closure already returns.
                        let is_fresh_arrow = matches!(task.kind(), ExprKind::ArrowFn { .. });
                        let closure = match task.kind() {
                            ExprKind::ArrowFn {
                                is_async,
                                params,
                                ret_type,
                                body,
                                ..
                            } => self.emit_contextual_arrow_fn(
                                params,
                                ret_type,
                                body,
                                &[],
                                &task_ret,
                                *is_async,
                                true,
                            )?,
                            _ => self.emit_expr_as(
                                task,
                                &Type::Function {
                                    params: Vec::new(),
                                    ret: task_ret.clone(),
                                },
                            )?,
                        }
                        .into_struct_value();
                        // A freshly built arrow literal's environment (if it
                        // captured anything) exists only for this one call,
                        // `emit_contextual_arrow_fn` just registered its
                        // destructor as `pending_closure_drop_fn`. A `task`
                        // that instead names an existing closure value is not
                        // ours to free: it may still be referenced elsewhere.
                        let environment_drop = is_fresh_arrow
                            .then(|| self.pending_closure_drop_fn.take())
                            .flatten();
                        let function = self
                            .builder
                            .build_extract_value(closure, 0, "tasks.spawn.function")
                            .unwrap()
                            .into_pointer_value();
                        let environment = self
                            .builder
                            .build_extract_value(closure, 1, "tasks.spawn.environment")
                            .unwrap();
                        let call = self
                            .builder
                            .build_indirect_call(
                                self.llvm_closure_fn_type(&[], &task_ret),
                                function,
                                &[environment.into()],
                                "tasks.spawn.call",
                            )
                            .map_err(|error| error.to_string())?;
                        let result = call
                            .try_as_basic_value()
                            .basic()
                            .ok_or("internal: spawn task lost its returned Promise")?;
                        if let Some(drop_fn) = environment_drop {
                            self.builder
                                .build_call(drop_fn, &[environment.into()], "")
                                .unwrap();
                        }
                        return Ok(result);
                    }
                    "__tyrus_task_channel" => {
                        if args.len() > 1 {
                            return Err(format!(
                                "error: `channel` expects 0 or 1 arguments, found {}",
                                args.len()
                            ));
                        }
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        // `capacity?: usize`: an `Optional` is always a
                        // pointer (null for `None`), matching how
                        // `__tyrus_net_resolve`'s own `timeoutMs?: u64`
                        // already crosses the ABI, necessary here because a
                        // provided argument can itself be a runtime-absent
                        // `usize?` value, not just an omitted argument.
                        let capacity = if let Some(arg) = args.first() {
                            self.emit_expr_as(arg, &Type::Optional(Box::new(Type::Usize)))?
                                .into_pointer_value()
                        } else {
                            pointer.const_null()
                        };
                        let pair_type = self
                            .context
                            .struct_type(&[pointer.into(), pointer.into()], false);
                        let out = self
                            .builder
                            .build_alloca(pair_type, "channel.pair")
                            .map_err(|error| error.to_string())?;
                        let channel_new = self.declare_libc_fn(
                            "tyrus_channel_new",
                            &[pointer.into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(channel_new, &[capacity.into(), out.into()], "")
                            .unwrap();
                        // `capacity?` crosses the ABI as a pointer to a boxed
                        // `usize`, and the runtime copies the value out before
                        // returning, so the box is dead the moment this call
                        // is done. `emit_optional_box` deliberately registers
                        // no release of its own, which left these eight bytes
                        // leaking once per channel; freeing it here, where its
                        // lifetime provably ends, needs none of the ownership
                        // machinery that gap is about.
                        if !args.is_empty() {
                            let free = self.declare_libc_fn("free", &[pointer.into()], None);
                            self.builder
                                .build_call(free, &[capacity.into()], "")
                                .unwrap();
                        }
                        return self
                            .builder
                            .build_load(pair_type, out, "channel.pair.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_task_mutex_new" => {
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let Some(value) = args.first() else {
                            return Err("error: `Mutex` expects a value argument".to_string());
                        };
                        let payload_ty = type_args
                            .first()
                            .cloned()
                            .or_else(|| self.expr_type_hint(value))
                            .ok_or_else(|| {
                                "error: cannot infer `Mutex` payload type".to_string()
                            })?;
                        let emitted = self.emit_expr_as(value, &payload_ty)?;
                        let emitted = if matches!(transparent_codegen_type(&payload_ty), Type::Str)
                        {
                            self.emit_string_clone(
                                emitted.into_struct_value(),
                                "mutex.new.string.clone",
                            )?
                        } else {
                            emitted
                        };
                        let boxed =
                            self.heap_alloc(self.llvm_type(&payload_ty), "mutex.new.payload")?;
                        self.builder
                            .build_store(boxed, emitted)
                            .map_err(|error| error.to_string())?;
                        let drop_symbol = match transparent_codegen_type(&payload_ty) {
                            Type::Str => "tyrus_drop_async_string",
                            Type::Array(element) if element.is_copy() => {
                                "tyrus_drop_async_copy_array"
                            }
                            _ if payload_ty.is_copy() => "tyrus_drop_async_box",
                            _ => {
                                return Err(format!(
                                    "error: `Mutex<{payload_ty}>` payload is not supported by native code generation"
                                ));
                            }
                        };
                        let drop_payload =
                            self.declare_libc_fn(drop_symbol, &[pointer.into()], None);
                        let mutex_new = self.declare_libc_fn(
                            "tyrus_mutex_new",
                            &[pointer.into(), pointer.into()],
                            Some(pointer.into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                mutex_new,
                                &[
                                    boxed.into(),
                                    drop_payload.as_global_value().as_pointer_value().into(),
                                ],
                                "mutex.new",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "__tyrus_task_rwlock_new" => {
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let Some(value) = args.first() else {
                            return Err("error: `RwLock` expects a value argument".to_string());
                        };
                        let payload_ty = type_args
                            .first()
                            .cloned()
                            .or_else(|| self.expr_type_hint(value))
                            .ok_or_else(|| {
                                "error: cannot infer `RwLock` payload type".to_string()
                            })?;
                        let emitted = self.emit_expr_as(value, &payload_ty)?;
                        let emitted = if matches!(transparent_codegen_type(&payload_ty), Type::Str)
                        {
                            self.emit_string_clone(
                                emitted.into_struct_value(),
                                "rwlock.new.string.clone",
                            )?
                        } else {
                            emitted
                        };
                        let boxed =
                            self.heap_alloc(self.llvm_type(&payload_ty), "rwlock.new.payload")?;
                        self.builder
                            .build_store(boxed, emitted)
                            .map_err(|error| error.to_string())?;
                        let drop_symbol = match transparent_codegen_type(&payload_ty) {
                            Type::Str => "tyrus_drop_async_string",
                            Type::Array(element) if element.is_copy() => {
                                "tyrus_drop_async_copy_array"
                            }
                            _ if payload_ty.is_copy() => "tyrus_drop_async_box",
                            _ => {
                                return Err(format!(
                                    "error: `RwLock<{payload_ty}>` payload is not supported by native code generation"
                                ));
                            }
                        };
                        let drop_payload =
                            self.declare_libc_fn(drop_symbol, &[pointer.into()], None);
                        let rwlock_new = self.declare_libc_fn(
                            "tyrus_rwlock_new",
                            &[pointer.into(), pointer.into()],
                            Some(pointer.into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                rwlock_new,
                                &[
                                    boxed.into(),
                                    drop_payload.as_global_value().as_pointer_value().into(),
                                ],
                                "rwlock.new",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "__tyrus_task_semaphore_new" => {
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let Some(permits) = args.first() else {
                            return Err(
                                "error: `Semaphore` expects a `permits` argument".to_string()
                            );
                        };
                        let permits = self.emit_expr_as(permits, &Type::Usize)?;
                        let semaphore_new = self.declare_libc_fn(
                            "tyrus_semaphore_new",
                            &[self.usize_type().into()],
                            Some(pointer.into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(semaphore_new, &[permits.into()], "semaphore.new")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "__tyrus_task_joinAll" => {
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let Some(values) = args.first() else {
                            return Err("error: `joinAll` expects an array".to_string());
                        };
                        let payload = type_args.first().cloned().or_else(|| {
                            let Type::Array(element) = self.expr_type_hint(values)? else {
                                return None;
                            };
                            crate::core::join_handle_payload(&element).cloned()
                        });
                        let payload = payload.ok_or_else(|| {
                            "error: cannot infer `joinAll` payload type".to_string()
                        })?;
                        let (element_size, _) = self.type_layout(&payload);
                        if element_size == 0 {
                            return Err(format!(
                                "error: `joinAll` payload `{payload}` has no native size"
                            ));
                        }
                        if !payload.is_copy() && !self.async_owned_value_supported(&payload) {
                            return Err(format!(
                                "error: `joinAll` payload `{payload}` is not supported by native code generation"
                            ));
                        }
                        let array = self.emit_expr(values)?.into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "join_all.inputs.data")
                            .unwrap();
                        let len = self
                            .builder
                            .build_extract_value(array, 1, "join_all.inputs.len")
                            .unwrap();
                        let drop_array = self.emit_promise_all_array_drop(&payload)?;
                        let combinator = self.declare_libc_fn(
                            "tyrus_promise_all_typed",
                            &[
                                pointer.into(),
                                self.usize_type().into(),
                                self.usize_type().into(),
                                pointer.into(),
                            ],
                            Some(pointer.into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                combinator,
                                &[
                                    data.into(),
                                    len.into(),
                                    self.usize_type()
                                        .const_int(element_size as u64, false)
                                        .into(),
                                    drop_array.as_global_value().as_pointer_value().into(),
                                ],
                                "tasks.join_all",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        if let ExprKind::ArrayLit(elements) = values.kind() {
                            let promise_free =
                                self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
                            for (index, element) in elements.iter().enumerate() {
                                let is_owned_ident = matches!(element.kind(), ExprKind::Ident(_))
                                    && self
                                        .expr_type_hint(element)
                                        .map(|ty| self.resolve_type(&ty))
                                        .is_some_and(|ty| {
                                            matches!(
                                                transparent_codegen_type(&ty),
                                                Type::Apply { name, args }
                                                    if name == "JoinHandle" && args.len() == 1
                                            )
                                        });
                                if !self.owned_join_handle_expression(element) && !is_owned_ident {
                                    continue;
                                }
                                let element_pointer = unsafe {
                                    self.builder
                                        .build_gep(
                                            pointer,
                                            data.into_pointer_value(),
                                            &[self.usize_type().const_int(index as u64, false)],
                                            "join_all.input.owned",
                                        )
                                        .unwrap()
                                };
                                let promise = self
                                    .builder
                                    .build_load(pointer, element_pointer, "join_all.input.release")
                                    .unwrap();
                                self.builder
                                    .build_call(promise_free, &[promise.into()], "")
                                    .unwrap();
                            }
                            let free = self.declare_libc_fn("free", &[pointer.into()], None);
                            self.builder.build_call(free, &[data.into()], "").unwrap();
                        }
                        return Ok(result);
                    }
                    "__tyrus_task_race" => {
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let Some(values) = args.first() else {
                            return Err("error: `race` expects an array".to_string());
                        };
                        let array = self.emit_expr(values)?.into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "tasks.race.inputs.data")
                            .unwrap();
                        let len = self
                            .builder
                            .build_extract_value(array, 1, "tasks.race.inputs.len")
                            .unwrap();
                        let combinator = self.declare_libc_fn(
                            "tyrus_task_race",
                            &[pointer.into(), self.usize_type().into()],
                            Some(pointer.into()),
                        );
                        let result = self
                            .builder
                            .build_call(combinator, &[data.into(), len.into()], "tasks.race")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        if let ExprKind::ArrayLit(elements) = values.kind() {
                            let promise_free =
                                self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
                            for (index, element) in elements.iter().enumerate() {
                                let is_owned_ident = matches!(element.kind(), ExprKind::Ident(_))
                                    && self
                                        .expr_type_hint(element)
                                        .map(|ty| self.resolve_type(&ty))
                                        .is_some_and(|ty| {
                                            matches!(
                                                transparent_codegen_type(&ty),
                                                Type::Apply { name, args }
                                                    if name == "JoinHandle" && args.len() == 1
                                            )
                                        });
                                if !self.owned_join_handle_expression(element) && !is_owned_ident {
                                    continue;
                                }
                                let element_pointer = unsafe {
                                    self.builder
                                        .build_gep(
                                            pointer,
                                            data.into_pointer_value(),
                                            &[self.usize_type().const_int(index as u64, false)],
                                            "tasks.race.input.owned",
                                        )
                                        .unwrap()
                                };
                                let promise = self
                                    .builder
                                    .build_load(
                                        pointer,
                                        element_pointer,
                                        "tasks.race.input.release",
                                    )
                                    .unwrap();
                                self.builder
                                    .build_call(promise_free, &[promise.into()], "")
                                    .unwrap();
                            }
                            let free = self.declare_libc_fn("free", &[pointer.into()], None);
                            self.builder.build_call(free, &[data.into()], "").unwrap();
                        }
                        return Ok(result);
                    }
                    "__tyrus_task_timeout" => {
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `timeout` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let ms = self.emit_expr_as(&args[0], &Type::U64)?;
                        let task = self.emit_expr(&args[1])?;
                        let combinator = self.declare_libc_fn(
                            "tyrus_task_timeout",
                            &[self.context.i64_type().into(), pointer.into()],
                            Some(pointer.into()),
                        );
                        let result = self
                            .builder
                            .build_call(combinator, &[ms.into(), task.into()], "tasks.timeout")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        if self.owned_promise_expression(&args[1]) {
                            let free =
                                self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
                            self.builder.build_call(free, &[task.into()], "").unwrap();
                        }
                        return Ok(result);
                    }
                    "__tyrus_net_resolve" => {
                        if !(args.len() == 1 || args.len() == 2) {
                            return Err(format!(
                                "error: `resolve` expects 1 or 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let host = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let timeout = if args.len() == 2 {
                            self.emit_expr_as(&args[1], &Type::Optional(Box::new(Type::U64)))?
                        } else {
                            self.context
                                .ptr_type(inkwell::AddressSpace::default())
                                .const_null()
                                .into()
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let resolve = self.declare_libc_fn(
                            "tyrus_net_resolve",
                            &[self.string_abi_type(), pointer.into()],
                            Some(pointer.into()),
                        );
                        let promise = self
                            .builder
                            .build_call(resolve, &[host.into(), timeout.into()], "net.resolve")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.emit_native_string_argument_release(host, &args[0])?;
                        return Ok(promise);
                    }
                    "__tyrus_net_reverseLookup" => {
                        if !(args.len() == 1 || args.len() == 2) {
                            return Err(format!(
                                "error: `reverseLookup` expects 1 or 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let address = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let timeout = if args.len() == 2 {
                            self.emit_expr_as(&args[1], &Type::Optional(Box::new(Type::U64)))?
                        } else {
                            self.context
                                .ptr_type(inkwell::AddressSpace::default())
                                .const_null()
                                .into()
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let reverse = self.declare_libc_fn(
                            "tyrus_net_reverse_lookup",
                            &[self.string_abi_type(), pointer.into()],
                            Some(pointer.into()),
                        );
                        let promise = self
                            .builder
                            .build_call(
                                reverse,
                                &[address.into(), timeout.into()],
                                "net.reverseLookup",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.emit_native_string_argument_release(address, &args[0])?;
                        return Ok(promise);
                    }
                    "__tyrus_http_fetch" => {
                        if args.is_empty() || args.len() > 2 {
                            return Err(format!(
                                "error: `fetch` expects 1 to 2 argument(s), found {}",
                                args.len()
                            ));
                        }
                        let url = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let options = match args.get(1) {
                            Some(options) => Some(self.emit_fetch_options(Some(options), None)?),
                            None => None,
                        };
                        let fetch = self.declare_libc_fn(
                            "tyrus_http_fetch",
                            &[self.string_abi_type(), pointer.into()],
                            Some(pointer.into()),
                        );
                        let argument = options.unwrap_or_else(|| pointer.const_null());
                        let promise = self
                            .builder
                            .build_call(fetch, &[url.into(), argument.into()], "http.fetch")
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or("internal: `fetch` did not return a promise")?;
                        self.emit_native_string_argument_release(url, &args[0])?;
                        return Ok(promise);
                    }
                    "__tyrus_http_connectWebSocket" => {
                        if !(args.len() == 1 || args.len() == 2) {
                            return Err(format!(
                                "error: `connectWebSocket` expects 1 to 2 argument(s), found {}",
                                args.len()
                            ));
                        }
                        let url = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        // `string[]?` is already a nullable pointer to the boxed
                        // array, which is the `*const TyrusStringArray` the
                        // runtime reads; absence is the null pointer.
                        let protocols = if args.len() == 2 {
                            self.emit_expr_as(
                                &args[1],
                                &Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
                            )?
                        } else {
                            pointer.const_null().into()
                        };
                        let connect = self.declare_libc_fn(
                            "tyrus_http_websocket_connect",
                            &[self.string_abi_type(), pointer.into()],
                            Some(pointer.into()),
                        );
                        let promise = self
                            .builder
                            .build_call(
                                connect,
                                &[url.into(), protocols.into()],
                                "http.connectWebSocket",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or("internal: `connectWebSocket` did not return a promise")?;
                        if args.len() == 2 {
                            self.release_borrowed_optional_array_argument(
                                &args[1],
                                protocols,
                                &Type::Str,
                            )?;
                        }
                        self.emit_native_string_argument_release(url, &args[0])?;
                        return Ok(promise);
                    }
                    "__tyrus_net_tcpConnect" => {
                        if !(args.len() == 1 || args.len() == 2) {
                            return Err(format!(
                                "error: `tcpConnect` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let address = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let timeout = if args.len() == 2 {
                            self.emit_expr_as(&args[1], &Type::Optional(Box::new(Type::U64)))?
                        } else {
                            self.context
                                .ptr_type(inkwell::AddressSpace::default())
                                .const_null()
                                .into()
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let connect = self.declare_libc_fn(
                            "tyrus_net_tcp_connect",
                            &[self.string_abi_type(), pointer.into()],
                            Some(pointer.into()),
                        );
                        let promise = self
                            .builder
                            .build_call(
                                connect,
                                &[address.into(), timeout.into()],
                                "net.tcpConnect",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        if args.len() == 2 {
                            self.release_borrowed_optional_argument(&args[1], timeout);
                        }
                        self.emit_native_string_argument_release(address, &args[0])?;
                        return Ok(promise);
                    }
                    "__tyrus_net_tcpListen" => {
                        if !(args.len() == 1 || args.len() == 2) {
                            return Err(format!(
                                "error: `tcpListen` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let address = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let timeout = if args.len() == 2 {
                            self.emit_expr_as(&args[1], &Type::Optional(Box::new(Type::U64)))?
                        } else {
                            self.context
                                .ptr_type(inkwell::AddressSpace::default())
                                .const_null()
                                .into()
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let listen = self.declare_libc_fn(
                            "tyrus_net_tcp_listen",
                            &[self.string_abi_type(), pointer.into()],
                            Some(pointer.into()),
                        );
                        let promise = self
                            .builder
                            .build_call(listen, &[address.into(), timeout.into()], "net.tcpListen")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        if args.len() == 2 {
                            self.release_borrowed_optional_argument(&args[1], timeout);
                        }
                        self.emit_native_string_argument_release(address, &args[0])?;
                        return Ok(promise);
                    }
                    "__tyrus_net_udpBind" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `udpBind` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let address = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let bind = self.declare_libc_fn(
                            "tyrus_net_udp_bind",
                            &[self.string_abi_type()],
                            Some(pointer.into()),
                        );
                        let promise = self
                            .builder
                            .build_call(bind, &[address.into()], "net.udpBind")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.emit_native_string_argument_release(address, &args[0])?;
                        return Ok(promise);
                    }
                    "__tyrus_net_ping" | "__tyrus_net_traceroute" => {
                        if !(args.len() == 1 || args.len() == 2) {
                            return Err(format!(
                                "error: network probe expects 1 or 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let address = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let timeout = if args.len() == 2 {
                            self.emit_expr_as(&args[1], &Type::Optional(Box::new(Type::U64)))?
                        } else {
                            self.context
                                .ptr_type(inkwell::AddressSpace::default())
                                .const_null()
                                .into()
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let symbol = if callee == "__tyrus_net_ping" {
                            "tyrus_net_ping"
                        } else {
                            "tyrus_net_traceroute"
                        };
                        // The address is text; the timeout is a boxed `u64?`.
                        let probe = self.declare_libc_fn(
                            symbol,
                            &[self.string_abi_type(), pointer.into()],
                            Some(pointer.into()),
                        );
                        let promise = self
                            .builder
                            .build_call(probe, &[address.into(), timeout.into()], "net.probe")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.emit_native_string_argument_release(address, &args[0])?;
                        return Ok(promise);
                    }
                    "__tyrus_net_supportsIcmp" => {
                        if !args.is_empty() {
                            return Err(format!(
                                "error: `supportsIcmp` expects 0 arguments, found {}",
                                args.len()
                            ));
                        }
                        let symbol = self.declare_libc_fn(
                            "tyrus_net_supports_icmp",
                            &[],
                            Some(self.context.bool_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(symbol, &[], "net.supportsIcmp")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "__tyrus_http_createRouter" => return self.emit_http_router_new(args),
                    "__tyrus_os_platform" => {
                        let platform = self.declare_libc_fn(
                            "tyrus_os_platform",
                            &[],
                            Some(self.context.i32_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(platform, &[], "os.platform")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "__tyrus_os_arch" => {
                        let arch = self.declare_libc_fn(
                            "tyrus_os_arch",
                            &[],
                            Some(self.context.i32_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(arch, &[], "os.arch")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "__tyrus_os_hostname"
                    | "__tyrus_os_release"
                    | "__tyrus_os_systemName"
                    | "__tyrus_os_locale"
                    | "__tyrus_os_language"
                    | "__tyrus_os_userName"
                    | "__tyrus_os_homeDir"
                    | "__tyrus_os_cacheDir"
                    | "__tyrus_os_configDir"
                    | "__tyrus_os_dataDir"
                    | "__tyrus_os_tempDir" => {
                        let c_fn_name = match callee.as_str() {
                            "__tyrus_os_hostname" => "tyrus_os_hostname",
                            "__tyrus_os_release" => "tyrus_os_release",
                            "__tyrus_os_systemName" => "tyrus_os_system_name",
                            "__tyrus_os_locale" => "tyrus_os_locale",
                            "__tyrus_os_language" => "tyrus_os_language",
                            "__tyrus_os_userName" => "tyrus_os_user_name",
                            "__tyrus_os_homeDir" => "tyrus_os_home_dir",
                            "__tyrus_os_cacheDir" => "tyrus_os_cache_dir",
                            "__tyrus_os_configDir" => "tyrus_os_config_dir",
                            "__tyrus_os_dataDir" => "tyrus_os_data_dir",
                            _ => "tyrus_os_temp_dir",
                        };
                        let fn_val =
                            self.declare_libc_fn(c_fn_name, &[], Some(self.string_abi_type()));
                        let result = self
                            .builder
                            .build_call(fn_val, &[], "os.string")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.record_owned_native_result(result, Type::Str);
                        return Ok(result);
                    }
                    "__tyrus_os_desktopDir"
                    | "__tyrus_os_documentsDir"
                    | "__tyrus_os_whoami"
                    | "__tyrus_os_clipboardRead" => {
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let c_fn_name = match callee.as_str() {
                            "__tyrus_os_desktopDir" => "tyrus_os_desktop_dir",
                            "__tyrus_os_documentsDir" => "tyrus_os_documents_dir",
                            "__tyrus_os_whoami" => "tyrus_os_whoami",
                            _ => "tyrus_os_clipboard_read",
                        };
                        // A `string?`, so a pointer to a boxed string rather
                        // than a string.
                        let fn_val = self.declare_libc_fn(c_fn_name, &[], Some(pointer.into()));
                        let result = self
                            .builder
                            .build_call(fn_val, &[], "os.optional_string")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        // Already boxed on the runtime side (`box_optional_pointer` in
                        // `os.rs`): the pointer this call returns already *is* the
                        // `Optional<Str>` box, malloc'd storage holding the payload
                        // pointer, never the raw payload pointer standing in for one.
                        self.record_owned_native_result(
                            result,
                            Type::Optional(Box::new(Type::Str)),
                        );
                        return Ok(result);
                    }
                    "__tyrus_os_appDataDir" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `appDataDir` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let app = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_os_app_data_dir",
                            &[self.string_abi_type()],
                            Some(self.string_abi_type()),
                        );
                        let result = self
                            .builder
                            .build_call(fn_val, &[app.into()], "os.appDataDir")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.record_owned_native_result(result, Type::Str);
                        return Ok(result);
                    }
                    "__tyrus_os_userInfo" => {
                        let struct_ty = self.llvm_type(&Type::Named("UserInfo".to_string()));
                        let slot = self.builder.build_alloca(struct_ty, "os.userInfo").unwrap();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val =
                            self.declare_libc_fn("tyrus_os_user_info", &[pointer.into()], None);
                        self.builder.build_call(fn_val, &[slot.into()], "").unwrap();
                        let result = self
                            .builder
                            .build_load(struct_ty, slot, "os.userInfo.value")
                            .unwrap();
                        self.record_owned_native_result(
                            result,
                            Type::Named("UserInfo".to_string()),
                        );
                        return Ok(result);
                    }
                    "__tyrus_os_cpus" => {
                        let array_ty = self
                            .llvm_type(&Type::Array(Box::new(Type::Named("CpuInfo".to_string()))));
                        let slot = self.builder.build_alloca(array_ty, "os.cpus").unwrap();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn("tyrus_os_cpus", &[pointer.into()], None);
                        self.builder.build_call(fn_val, &[slot.into()], "").unwrap();
                        let result = self
                            .builder
                            .build_load(array_ty, slot, "os.cpus.value")
                            .unwrap();
                        self.record_owned_native_result(
                            result,
                            Type::Array(Box::new(Type::Named("CpuInfo".to_string()))),
                        );
                        return Ok(result);
                    }
                    "__tyrus_os_networkInterfaces" => {
                        let array_ty = self.llvm_type(&Type::Array(Box::new(Type::Named(
                            "NetworkInterface".to_string(),
                        ))));
                        let slot = self
                            .builder
                            .build_alloca(array_ty, "os.networkInterfaces")
                            .unwrap();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_os_network_interfaces",
                            &[pointer.into()],
                            None,
                        );
                        self.builder.build_call(fn_val, &[slot.into()], "").unwrap();
                        let result = self
                            .builder
                            .build_load(array_ty, slot, "os.networkInterfaces.value")
                            .unwrap();
                        self.record_owned_native_result(
                            result,
                            Type::Array(Box::new(Type::Named("NetworkInterface".to_string()))),
                        );
                        return Ok(result);
                    }
                    "__tyrus_os_totalMem" | "__tyrus_os_freeMem" | "__tyrus_os_uptime" => {
                        let c_fn_name = match callee.as_str() {
                            "__tyrus_os_totalMem" => "tyrus_os_total_mem",
                            "__tyrus_os_freeMem" => "tyrus_os_free_mem",
                            _ => "tyrus_os_uptime",
                        };
                        let fn_val = self.declare_libc_fn(
                            c_fn_name,
                            &[],
                            Some(self.context.i64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[], "os.u64")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "__tyrus_os_loadAvg" => {
                        let array_ty = self.llvm_type(&Type::Array(Box::new(Type::F64)));
                        let slot = self.builder.build_alloca(array_ty, "os.loadAvg").unwrap();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val =
                            self.declare_libc_fn("tyrus_os_load_avg", &[pointer.into()], None);
                        self.builder.build_call(fn_val, &[slot.into()], "").unwrap();
                        let result = self
                            .builder
                            .build_load(array_ty, slot, "os.loadAvg.value")
                            .unwrap();
                        self.record_owned_native_result(result, Type::Array(Box::new(Type::F64)));
                        return Ok(result);
                    }
                    "__tyrus_os_battery" => {
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val =
                            self.declare_libc_fn("tyrus_os_battery", &[], Some(pointer.into()));
                        let result = self
                            .builder
                            .build_call(fn_val, &[], "os.battery")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.record_owned_native_result(
                            result,
                            Type::Optional(Box::new(Type::Named("BatteryInfo".to_string()))),
                        );
                        return Ok(result);
                    }
                    "__tyrus_net_parseIpAddress" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `parseIpAddress` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let input = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_net_parse_ip_address",
                            &[self.string_abi_type()],
                            Some(pointer.into()),
                        );
                        let result = self
                            .builder
                            .build_call(fn_val, &[input.into()], "net.parseIpAddress")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.record_owned_native_result(
                            result,
                            Type::Optional(Box::new(Type::Named("IpAddress".to_string()))),
                        );
                        return Ok(result);
                    }
                    "__tyrus_net_parseSocketAddress" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `parseSocketAddress` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let input = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_net_parse_socket_address",
                            &[self.string_abi_type()],
                            Some(pointer.into()),
                        );
                        let result = self
                            .builder
                            .build_call(fn_val, &[input.into()], "net.parseSocketAddress")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.record_owned_native_result(
                            result,
                            Type::Optional(Box::new(Type::Named("SocketAddress".to_string()))),
                        );
                        return Ok(result);
                    }
                    "__tyrus_os_cpuTemp" => {
                        if args.len() > 1 {
                            return Err(format!(
                                "error: `cpuTemp` expects at most 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let default_unit = Expr::synthetic(ExprKind::StrLit("celsius".to_string()));
                        let unit_arg = args.first().unwrap_or(&default_unit);
                        let unit = self.emit_expr_as(unit_arg, &Type::Str)?.into_struct_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_os_cpu_temp",
                            &[self.string_abi_type()],
                            Some(pointer.into()),
                        );
                        let result = self
                            .builder
                            .build_call(fn_val, &[unit.into()], "os.cpuTemp")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.record_owned_native_result(
                            result,
                            Type::Optional(Box::new(Type::F32)),
                        );
                        return Ok(result);
                    }
                    "__tyrus_os_notify" => {
                        if !(2..=3).contains(&args.len()) {
                            return Err(format!(
                                "error: `notify` expects 2 or 3 arguments, found {}",
                                args.len()
                            ));
                        }
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let title = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let body = self.emit_expr_as(&args[1], &Type::Str)?.into_struct_value();
                        let default_options = Expr::synthetic(ExprKind::ObjectLit(Vec::new()));
                        let options_arg = args.get(2).unwrap_or(&default_options);
                        let options_type = Type::Named("NotifyOptions".to_string());
                        let options = self.emit_expr_as(options_arg, &options_type)?;
                        let options_slot = self
                            .builder
                            .build_alloca(self.llvm_type(&options_type), "os.notify.options")
                            .unwrap();
                        self.builder.build_store(options_slot, options).unwrap();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_os_notify",
                            &[
                                self.string_abi_type(),
                                self.string_abi_type(),
                                pointer.into(),
                            ],
                            None,
                        );
                        self.builder
                            .build_call(
                                fn_val,
                                &[title.into(), body.into(), options_slot.into()],
                                "",
                            )
                            .unwrap();
                        return Ok(self.context.i32_type().const_zero().into());
                    }
                    "__tyrus_os_requestAttention" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `requestAttention` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let critical = self.emit_expr_as(&args[0], &Type::Bool)?.into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_os_request_attention",
                            &[self.context.bool_type().into()],
                            None,
                        );
                        self.builder
                            .build_call(fn_val, &[critical.into()], "")
                            .unwrap();
                        return Ok(self.context.i32_type().const_zero().into());
                    }
                    "__tyrus_os_revealInFolder" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `revealInFolder` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let path = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_os_reveal_in_folder",
                            &[self.string_abi_type()],
                            None,
                        );
                        self.builder.build_call(fn_val, &[path.into()], "").unwrap();
                        return Ok(self.context.i32_type().const_zero().into());
                    }
                    "__tyrus_os_clipboardWrite" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `clipboardWrite` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let text = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_os_clipboard_write",
                            &[self.string_abi_type()],
                            None,
                        );
                        self.builder.build_call(fn_val, &[text.into()], "").unwrap();
                        return Ok(self.context.i32_type().const_zero().into());
                    }
                    "__tyrus_os_openUrl" | "__tyrus_os_trash" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `{}` expects 1 argument, found {}",
                                if callee == "__tyrus_os_openUrl" {
                                    "openUrl"
                                } else {
                                    "trash"
                                },
                                args.len()
                            ));
                        }
                        let target = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let c_fn_name = if callee == "__tyrus_os_openUrl" {
                            "tyrus_os_open_url"
                        } else {
                            "tyrus_os_trash"
                        };
                        let fn_val = self.declare_libc_fn(
                            c_fn_name,
                            &[self.string_abi_type()],
                            Some(self.context.bool_type().into()),
                        );
                        self.builder
                            .build_call(fn_val, &[target.into()], "os.result")
                            .unwrap();
                        self.guard_os_runtime_error()?;
                        return Ok(self.context.i32_type().const_zero().into());
                    }
                    "__tyrus_temporal_timezone_from" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `timeZone` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let name = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_timezone_from",
                            &[self.string_abi_type()],
                            Some(self.context.i32_type().into()),
                        );
                        let ordinal = self
                            .builder
                            .build_call(function, &[name.into()], "temporal.timezone")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.guard_temporal_runtime_error()?;
                        return Ok(ordinal);
                    }
                    "__tyrus_temporal_instant_now" => {
                        if !args.is_empty() {
                            return Err(format!(
                                "error: `instantNow` expects 0 arguments, found {}",
                                args.len()
                            ));
                        }
                        let instant_type = self.llvm_type(&Type::Named("Instant".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let result_slot = self
                            .builder
                            .build_alloca(instant_type, "temporal.instant.now.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_instant_now",
                            &[pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(function, &[result_slot.into()], "temporal.instant.now")
                            .map_err(|error| error.to_string())?;
                        return self
                            .builder
                            .build_load(instant_type, result_slot, "temporal.instant.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_instant_fromEpochMilliseconds" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `instantFromEpochMilliseconds` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let milliseconds = self.emit_expr_as(&args[0], &Type::I64)?;
                        let instant_type = self.llvm_type(&Type::Named("Instant".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let result_slot = self
                            .builder
                            .build_alloca(instant_type, "temporal.instant.from_ms.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_instant_from_epoch_milliseconds",
                            &[self.context.i64_type().into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[milliseconds.into(), result_slot.into()],
                                "temporal.instant.from_ms",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(instant_type, result_slot, "temporal.instant.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_instant_addDuration"
                    | "__tyrus_temporal_instant_subtractDuration" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `{}` expects 2 arguments, found {}",
                                callee,
                                args.len()
                            ));
                        }
                        let instant_type = self.llvm_type(&Type::Named("Instant".to_string()));
                        let duration_type = self.llvm_type(&Type::Named("Duration".to_string()));
                        let instant =
                            self.emit_expr_as(&args[0], &Type::Named("Instant".to_string()))?;
                        let duration =
                            self.emit_expr_as(&args[1], &Type::Named("Duration".to_string()))?;
                        let symbol = if callee.ends_with("addDuration") {
                            "tyrus_temporal_instant_add_duration"
                        } else {
                            "tyrus_temporal_instant_subtract_duration"
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let instant_slot = self
                            .builder
                            .build_alloca(instant_type, "temporal.instant.duration.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(instant_slot, instant)
                            .map_err(|error| error.to_string())?;
                        let duration_slot = self.native_value_slot(
                            duration_type,
                            duration,
                            "temporal.instant.duration.value",
                        )?;
                        let result_slot = self
                            .builder
                            .build_alloca(instant_type, "temporal.instant.duration.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            symbol,
                            &[pointer.into(), pointer.into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[
                                    instant_slot.into(),
                                    duration_slot.into(),
                                    result_slot.into(),
                                ],
                                "temporal.instant.duration",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(instant_type, result_slot, "temporal.instant.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDateTime_from"
                    | "__tyrus_temporal_plainYearMonth_from"
                    | "__tyrus_temporal_plainMonthDay_from" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `{}` expects 1 argument, found {}",
                                callee,
                                args.len()
                            ));
                        }
                        let type_name = if callee.contains("plainDateTime") {
                            "PlainDateTime"
                        } else if callee.contains("plainYearMonth") {
                            "PlainYearMonth"
                        } else {
                            "PlainMonthDay"
                        };
                        let input = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let result_type = self.llvm_type(&Type::Named(type_name.to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let symbol = if callee.contains("plainDateTime") {
                            "tyrus_temporal_plain_date_time_from"
                        } else if callee.contains("plainYearMonth") {
                            "tyrus_temporal_plain_year_month_from"
                        } else {
                            "tyrus_temporal_plain_month_day_from"
                        };
                        let result_slot = self
                            .builder
                            .build_alloca(result_type, "temporal.composite.from.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            symbol,
                            &[self.string_abi_type(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input.into(), result_slot.into()],
                                "temporal.composite.from",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(result_type, result_slot, "temporal.composite.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDateTime_fromFields"
                    | "__tyrus_temporal_plainYearMonth_fromFields"
                    | "__tyrus_temporal_plainMonthDay_fromFields" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `{}` expects 1 argument, found {}",
                                callee,
                                args.len()
                            ));
                        }
                        let type_name = if callee.contains("plainDateTime") {
                            "PlainDateTime"
                        } else if callee.contains("plainYearMonth") {
                            "PlainYearMonth"
                        } else {
                            "PlainMonthDay"
                        };
                        let value =
                            self.emit_expr_as(&args[0], &Type::Named(type_name.to_string()))?;
                        let value_type = self.llvm_type(&Type::Named(type_name.to_string()));
                        let symbol = if callee.contains("plainDateTime") {
                            "tyrus_temporal_plain_date_time_from_fields"
                        } else if callee.contains("plainYearMonth") {
                            "tyrus_temporal_plain_year_month_from_fields"
                        } else {
                            "tyrus_temporal_plain_month_day_from_fields"
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.composite.fields.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(input_slot, value)
                            .map_err(|error| error.to_string())?;
                        let result_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.composite.fields.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            symbol,
                            &[self.string_abi_type(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), result_slot.into()],
                                "temporal.composite.fields",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(value_type, result_slot, "temporal.composite.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDateTime_toString"
                    | "__tyrus_temporal_plainYearMonth_toString"
                    | "__tyrus_temporal_plainMonthDay_toString" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `{}` expects 1 argument, found {}",
                                callee,
                                args.len()
                            ));
                        }
                        let type_name = if callee.contains("plainDateTime") {
                            "PlainDateTime"
                        } else if callee.contains("plainYearMonth") {
                            "PlainYearMonth"
                        } else {
                            "PlainMonthDay"
                        };
                        let value =
                            self.emit_expr_as(&args[0], &Type::Named(type_name.to_string()))?;
                        let value_type = self.llvm_type(&Type::Named(type_name.to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let symbol = if callee.contains("plainDateTime") {
                            "tyrus_temporal_plain_date_time_to_string"
                        } else if callee.contains("plainYearMonth") {
                            "tyrus_temporal_plain_year_month_to_string"
                        } else {
                            "tyrus_temporal_plain_month_day_to_string"
                        };
                        let slot = self
                            .builder
                            .build_alloca(value_type, "temporal.composite.toString.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(slot, value)
                            .map_err(|error| error.to_string())?;
                        // The formatter answers with a `string` value, not a
                        // pointer: declaring it as one takes the first half of
                        // the value as the buffer and leaves the length field
                        // reading whatever the second register held.
                        let function = self.declare_libc_fn(
                            symbol,
                            &[pointer.into()],
                            Some(self.string_abi_type()),
                        );
                        let result = self
                            .builder
                            .build_call(function, &[slot.into()], "temporal.composite.toString")
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: temporal composite formatter returned no value"
                                    .to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        self.record_owned_native_result(result, Type::Str);
                        return Ok(result);
                    }
                    "__tyrus_temporal_plainDateTime_equals" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainDateTimeEquals` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let ty = self.llvm_type(&Type::Named("PlainDateTime".to_string()));
                        let left =
                            self.emit_expr_as(&args[0], &Type::Named("PlainDateTime".to_string()))?;
                        let right =
                            self.emit_expr_as(&args[1], &Type::Named("PlainDateTime".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let left_slot = self
                            .builder
                            .build_alloca(ty, "temporal.datetime.equals.left")
                            .map_err(|error| error.to_string())?;
                        let right_slot = self
                            .builder
                            .build_alloca(ty, "temporal.datetime.equals.right")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(left_slot, left)
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(right_slot, right)
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_date_time_equals",
                            &[pointer.into(), pointer.into()],
                            Some(self.context.bool_type().into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[left_slot.into(), right_slot.into()],
                                "temporal.datetime.equals",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: plainDateTimeEquals returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        return Ok(result);
                    }
                    "__tyrus_temporal_plainDateTime_with"
                    | "__tyrus_temporal_plainDateTime_addDuration"
                    | "__tyrus_temporal_plainDateTime_subtractDuration" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `{}` expects 2 arguments, found {}",
                                callee,
                                args.len()
                            ));
                        }
                        let value_type = self.llvm_type(&Type::Named("PlainDateTime".to_string()));
                        let left =
                            self.emit_expr_as(&args[0], &Type::Named("PlainDateTime".to_string()))?;
                        let right_type = if callee.ends_with("_with") {
                            "PlainDateTime"
                        } else {
                            "Duration"
                        };
                        let right =
                            self.emit_expr_as(&args[1], &Type::Named(right_type.to_string()))?;
                        let symbol = if callee.ends_with("_with") {
                            "tyrus_temporal_plain_date_time_with"
                        } else if callee.contains("subtract") {
                            "tyrus_temporal_plain_date_time_subtract_duration"
                        } else {
                            "tyrus_temporal_plain_date_time_add_duration"
                        };
                        let right_llvm = self.llvm_type(&Type::Named(right_type.to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let left_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.datetime.operation.left")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(left_slot, left)
                            .map_err(|error| error.to_string())?;
                        let right_slot = self.native_value_slot(
                            right_llvm,
                            right,
                            "temporal.datetime.operation.right",
                        )?;
                        let result_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.datetime.operation.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            symbol,
                            &[pointer.into(), pointer.into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[left_slot.into(), right_slot.into(), result_slot.into()],
                                "temporal.datetime.operation",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(
                                value_type,
                                result_slot,
                                "temporal.datetime.operation.value",
                            )
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDateTime_until"
                    | "__tyrus_temporal_plainDateTime_since" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `{}` expects 2 arguments, found {}",
                                callee,
                                args.len()
                            ));
                        }
                        let ty = self.llvm_type(&Type::Named("PlainDateTime".to_string()));
                        let duration = self.llvm_type(&Type::Named("Duration".to_string()));
                        let left =
                            self.emit_expr_as(&args[0], &Type::Named("PlainDateTime".to_string()))?;
                        let right =
                            self.emit_expr_as(&args[1], &Type::Named("PlainDateTime".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let left_slot = self
                            .builder
                            .build_alloca(ty, "temporal.datetime.difference.left")
                            .map_err(|error| error.to_string())?;
                        let right_slot = self
                            .builder
                            .build_alloca(ty, "temporal.datetime.difference.right")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(left_slot, left)
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(right_slot, right)
                            .map_err(|error| error.to_string())?;
                        let result_slot = self
                            .builder
                            .build_alloca(duration, "temporal.datetime.difference.result")
                            .map_err(|error| error.to_string())?;
                        let symbol = if callee.ends_with("_since") {
                            "tyrus_temporal_plain_date_time_since"
                        } else {
                            "tyrus_temporal_plain_date_time_until"
                        };
                        let function = self.declare_libc_fn(
                            symbol,
                            &[pointer.into(), pointer.into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[left_slot.into(), right_slot.into(), result_slot.into()],
                                "temporal.datetime.difference",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(duration, result_slot, "temporal.duration.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDate_untilWithOptions"
                    | "__tyrus_temporal_plainDate_sinceWithOptions"
                    | "__tyrus_temporal_plainTime_untilWithOptions"
                    | "__tyrus_temporal_plainTime_sinceWithOptions"
                    | "__tyrus_temporal_plainDateTime_untilWithOptions"
                    | "__tyrus_temporal_plainDateTime_sinceWithOptions" => {
                        if args.len() != 6 {
                            return Err(format!(
                                "error: `{}` expects 6 arguments, found {}",
                                callee,
                                args.len()
                            ));
                        }
                        let type_name = if callee.contains("plainDateTime") {
                            "PlainDateTime"
                        } else if callee.contains("plainTime") {
                            "PlainTime"
                        } else {
                            "PlainDate"
                        };
                        let value_type = self.llvm_type(&Type::Named(type_name.to_string()));
                        let duration_type = self.llvm_type(&Type::Named("Duration".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let start =
                            self.emit_expr_as(&args[0], &Type::Named(type_name.to_string()))?;
                        let end =
                            self.emit_expr_as(&args[1], &Type::Named(type_name.to_string()))?;
                        let largest = self.emit_expr_as(&args[2], &Type::Str)?;
                        let smallest = self.emit_expr_as(&args[3], &Type::Str)?;
                        let increment = self.emit_expr_as(&args[4], &Type::I64)?;
                        let mode = self.emit_expr_as(&args[5], &Type::Str)?;
                        let symbol = match (type_name, callee.ends_with("SinceWithOptions")) {
                            ("PlainDate", true) => "tyrus_temporal_plain_date_since_with_options",
                            ("PlainDate", false) => "tyrus_temporal_plain_date_until_with_options",
                            ("PlainTime", true) => "tyrus_temporal_plain_time_since_with_options",
                            ("PlainTime", false) => "tyrus_temporal_plain_time_until_with_options",
                            ("PlainDateTime", true) => {
                                "tyrus_temporal_plain_date_time_since_with_options"
                            }
                            _ => "tyrus_temporal_plain_date_time_until_with_options",
                        };
                        let start_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.difference.start")
                            .map_err(|error| error.to_string())?;
                        let end_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.difference.end")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(start_slot, start)
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(end_slot, end)
                            .map_err(|error| error.to_string())?;
                        let result_slot = self
                            .builder
                            .build_alloca(duration_type, "temporal.difference.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            symbol,
                            &[
                                pointer.into(),
                                pointer.into(),
                                pointer.into(),
                                pointer.into(),
                                self.context.i64_type().into(),
                                pointer.into(),
                                pointer.into(),
                            ],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[
                                    start_slot.into(),
                                    end_slot.into(),
                                    largest.into(),
                                    smallest.into(),
                                    increment.into(),
                                    mode.into(),
                                    result_slot.into(),
                                ],
                                "temporal.difference.options",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(duration_type, result_slot, "temporal.duration.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainYearMonth_add" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainYearMonthAdd` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let ty = self.llvm_type(&Type::Named("PlainYearMonth".to_string()));
                        let value = self
                            .emit_expr_as(&args[0], &Type::Named("PlainYearMonth".to_string()))?;
                        let months = self.emit_expr_as(&args[1], &Type::I64)?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self
                            .builder
                            .build_alloca(ty, "temporal.yearMonth.add.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(input_slot, value)
                            .map_err(|error| error.to_string())?;
                        let result_slot = self
                            .builder
                            .build_alloca(ty, "temporal.yearMonth.add.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_year_month_add",
                            &[
                                pointer.into(),
                                self.context.i64_type().into(),
                                pointer.into(),
                            ],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), months.into(), result_slot.into()],
                                "temporal.yearMonth.add",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(ty, result_slot, "temporal.yearMonth.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainMonthDay_toPlainDate" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainMonthDayToPlainDate` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let month_day = self.llvm_type(&Type::Named("PlainMonthDay".to_string()));
                        let date = self.llvm_type(&Type::Named("PlainDate".to_string()));
                        let value =
                            self.emit_expr_as(&args[0], &Type::Named("PlainMonthDay".to_string()))?;
                        let year = self.emit_expr_as(&args[1], &Type::I32)?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self.native_value_slot(
                            month_day,
                            value,
                            "temporal.monthDay.toDate.input",
                        )?;
                        let result_slot = self
                            .builder
                            .build_alloca(date, "temporal.monthDay.toDate.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_month_day_to_plain_date",
                            &[
                                pointer.into(),
                                self.context.i32_type().into(),
                                pointer.into(),
                            ],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), year.into(), result_slot.into()],
                                "temporal.monthDay.toDate",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(date, result_slot, "temporal.date.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_instant_toZonedDateTime" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `instantToZonedDateTime` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let instant =
                            self.emit_expr_as(&args[0], &Type::Named("Instant".to_string()))?;
                        let zone =
                            self.emit_expr_as(&args[1], &Type::Named("TimeZone".to_string()))?;
                        let instant_type = self.llvm_type(&Type::Named("Instant".to_string()));
                        let result_type = self.llvm_type(&Type::Named("ZonedDateTime".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let instant_slot = self
                            .builder
                            .build_alloca(instant_type, "temporal.instant.zoned.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(instant_slot, instant)
                            .map_err(|error| error.to_string())?;
                        let result_slot = self
                            .builder
                            .build_alloca(result_type, "temporal.instant.zoned.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_instant_to_zoned_date_time",
                            &[
                                pointer.into(),
                                self.context.i32_type().into(),
                                pointer.into(),
                            ],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[instant_slot.into(), zone.into(), result_slot.into()],
                                "temporal.instant.zoned",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(result_type, result_slot, "temporal.zoned.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDate_fromFields"
                    | "__tyrus_temporal_plainTime_fromFields" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `{}` expects 1 argument, found {}",
                                callee,
                                args.len()
                            ));
                        }
                        let type_name = if callee.contains("plainDate") {
                            "PlainDate"
                        } else {
                            "PlainTime"
                        };
                        let value =
                            self.emit_expr_as(&args[0], &Type::Named(type_name.to_string()))?;
                        let value_type = self.llvm_type(&Type::Named(type_name.to_string()));
                        let symbol = if callee.contains("plainDate") {
                            "tyrus_temporal_plain_date_from_fields"
                        } else {
                            "tyrus_temporal_plain_time_from_fields"
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.fields.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(input_slot, value)
                            .map_err(|error| error.to_string())?;
                        let result_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.fields.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            symbol,
                            &[self.string_abi_type(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), result_slot.into()],
                                "temporal.fields",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(value_type, result_slot, "temporal.fields.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDate_with" => {
                        let left =
                            self.emit_expr_as(&args[0], &Type::Named("PlainDate".to_string()))?;
                        let right =
                            self.emit_expr_as(&args[1], &Type::Named("PlainDate".to_string()))?;
                        let ty = self.llvm_type(&Type::Named("PlainDate".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let left_slot = self
                            .builder
                            .build_alloca(ty, "temporal.date.with.left")
                            .map_err(|error| error.to_string())?;
                        let right_slot = self
                            .builder
                            .build_alloca(ty, "temporal.date.with.right")
                            .map_err(|error| error.to_string())?;
                        let result_slot = self
                            .builder
                            .build_alloca(ty, "temporal.date.with.result")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(left_slot, left)
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(right_slot, right)
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_date_with",
                            &[pointer.into(), pointer.into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[left_slot.into(), right_slot.into(), result_slot.into()],
                                "temporal.date.with",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(ty, result_slot, "temporal.date.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDate_subtractDuration"
                    | "__tyrus_temporal_plainTime_subtractDuration"
                    | "__tyrus_temporal_zonedDateTime_addDuration" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `{}` expects 2 arguments, found {}",
                                callee,
                                args.len()
                            ));
                        }
                        let type_name = if callee.contains("plainDate") {
                            "PlainDate"
                        } else if callee.contains("plainTime") {
                            "PlainTime"
                        } else {
                            "ZonedDateTime"
                        };
                        let value =
                            self.emit_expr_as(&args[0], &Type::Named(type_name.to_string()))?;
                        let duration =
                            self.emit_expr_as(&args[1], &Type::Named("Duration".to_string()))?;
                        let value_type = self.llvm_type(&Type::Named(type_name.to_string()));
                        let duration_type = self.llvm_type(&Type::Named("Duration".to_string()));
                        let symbol = if callee.contains("plainDate") {
                            "tyrus_temporal_plain_date_subtract_duration"
                        } else if callee.contains("plainTime") {
                            "tyrus_temporal_plain_time_subtract_duration"
                        } else {
                            "tyrus_temporal_zoned_date_time_add_duration"
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.duration.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(input_slot, value)
                            .map_err(|error| error.to_string())?;
                        let duration_slot = self.native_value_slot(
                            duration_type,
                            duration,
                            "temporal.duration.argument",
                        )?;
                        let result_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.duration.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            symbol,
                            &[pointer.into(), pointer.into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), duration_slot.into(), result_slot.into()],
                                "temporal.duration.apply",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(value_type, result_slot, "temporal.duration.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDate_until"
                    | "__tyrus_temporal_plainDate_since"
                    | "__tyrus_temporal_plainTime_until"
                    | "__tyrus_temporal_plainTime_since"
                    | "__tyrus_temporal_zonedDateTime_until" => {
                        let type_name = if callee.contains("plainDate") {
                            "PlainDate"
                        } else if callee.contains("plainTime") {
                            "PlainTime"
                        } else {
                            "ZonedDateTime"
                        };
                        let left =
                            self.emit_expr_as(&args[0], &Type::Named(type_name.to_string()))?;
                        let right =
                            self.emit_expr_as(&args[1], &Type::Named(type_name.to_string()))?;
                        let value_type = self.llvm_type(&Type::Named(type_name.to_string()));
                        let duration_type = self.llvm_type(&Type::Named("Duration".to_string()));
                        let symbol = match callee.as_str() {
                            "__tyrus_temporal_plainDate_until" => "tyrus_temporal_plain_date_until",
                            "__tyrus_temporal_plainDate_since" => "tyrus_temporal_plain_date_since",
                            "__tyrus_temporal_plainTime_until" => "tyrus_temporal_plain_time_until",
                            "__tyrus_temporal_plainTime_since" => "tyrus_temporal_plain_time_since",
                            _ => "tyrus_temporal_zoned_date_time_until",
                        };
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let left_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.until.left")
                            .map_err(|error| error.to_string())?;
                        let right_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.until.right")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(left_slot, left)
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(right_slot, right)
                            .map_err(|error| error.to_string())?;
                        let result_slot = self
                            .builder
                            .build_alloca(duration_type, "temporal.until.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            symbol,
                            &[pointer.into(), pointer.into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[left_slot.into(), right_slot.into(), result_slot.into()],
                                "temporal.until",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(duration_type, result_slot, "temporal.duration.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_zonedDateTime_equals" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `zonedDateTimeEquals` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let ty = self.llvm_type(&Type::Named("ZonedDateTime".to_string()));
                        let left =
                            self.emit_expr_as(&args[0], &Type::Named("ZonedDateTime".to_string()))?;
                        let right =
                            self.emit_expr_as(&args[1], &Type::Named("ZonedDateTime".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let left_slot = self
                            .builder
                            .build_alloca(ty, "temporal.zoned.equals.left")
                            .map_err(|error| error.to_string())?;
                        let right_slot = self
                            .builder
                            .build_alloca(ty, "temporal.zoned.equals.right")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(left_slot, left)
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(right_slot, right)
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_zoned_date_time_equals",
                            &[pointer.into(), pointer.into()],
                            Some(self.context.bool_type().into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[left_slot.into(), right_slot.into()],
                                "temporal.zoned.equals",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: zonedDateTimeEquals returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        return Ok(result);
                    }
                    "__tyrus_temporal_zonedDateTime_format" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `zonedDateTimeFormat` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let value =
                            self.emit_expr_as(&args[0], &Type::Named("ZonedDateTime".to_string()))?;
                        let pattern = self.emit_expr_as(&args[1], &Type::Str)?;
                        let value_type = self.llvm_type(&Type::Named("ZonedDateTime".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.zoned.format.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(input_slot, value)
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_zoned_date_time_format",
                            &[pointer.into(), self.string_abi_type()],
                            Some(self.string_abi_type()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[input_slot.into(), pattern.into()],
                                "temporal.zoned.format",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: zonedDateTimeFormat returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        self.record_owned_native_result(result, Type::Str);
                        return Ok(result);
                    }
                    "__tyrus_temporal_instant_from" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `instantFrom` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let input = self.emit_expr_as(&args[0], &Type::Str)?;
                        let instant_type = self.llvm_type(&Type::Named("Instant".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let result_slot = self
                            .builder
                            .build_alloca(instant_type, "temporal.instant.from.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_instant_from",
                            &[self.string_abi_type(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input.into(), result_slot.into()],
                                "temporal.instant.from",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(instant_type, result_slot, "temporal.instant.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_zonedDateTime_from" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `zonedDateTimeFrom` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let input = self.emit_expr_as(&args[0], &Type::Str)?;
                        let result_type = self.llvm_type(&Type::Named("ZonedDateTime".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let result_slot = self
                            .builder
                            .build_alloca(result_type, "temporal.zoned.from.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_zoned_date_time_from",
                            &[self.string_abi_type(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input.into(), result_slot.into()],
                                "temporal.zoned.from",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(result_type, result_slot, "temporal.zoned.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_zonedDateTime_toInstant" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `zonedDateTimeToInstant` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let value =
                            self.emit_expr_as(&args[0], &Type::Named("ZonedDateTime".to_string()))?;
                        let value_type = self.llvm_type(&Type::Named("ZonedDateTime".to_string()));
                        let result_type = self.llvm_type(&Type::Named("Instant".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.zoned.instant.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(input_slot, value)
                            .map_err(|error| error.to_string())?;
                        let result_slot = self
                            .builder
                            .build_alloca(result_type, "temporal.zoned.instant.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_zoned_date_time_to_instant",
                            &[pointer.into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), result_slot.into()],
                                "temporal.zoned.instant",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(result_type, result_slot, "temporal.instant.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_zonedDateTime_toString" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `zonedDateTimeToString` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let value =
                            self.emit_expr_as(&args[0], &Type::Named("ZonedDateTime".to_string()))?;
                        let value_type = self.llvm_type(&Type::Named("ZonedDateTime".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.zoned.string.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(input_slot, value)
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_zoned_date_time_to_string",
                            &[pointer.into()],
                            Some(self.string_abi_type()),
                        );
                        let result = self
                            .builder
                            .build_call(function, &[input_slot.into()], "temporal.zoned.string")
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: zonedDateTimeToString returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        self.record_owned_native_result(result, Type::Str);
                        return Ok(result);
                    }
                    "__tyrus_temporal_instant_toEpochMilliseconds" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `instantToEpochMilliseconds` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let instant =
                            self.emit_expr_as(&args[0], &Type::Named("Instant".to_string()))?;
                        let instant_type = self.llvm_type(&Type::Named("Instant".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self
                            .builder
                            .build_alloca(instant_type, "temporal.instant.to_ms.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(input_slot, instant)
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_instant_to_epoch_milliseconds",
                            &[pointer.into()],
                            Some(self.context.i64_type().into()),
                        );
                        let result = self
                            .builder
                            .build_call(function, &[input_slot.into()], "temporal.instant.to_ms")
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: instantToEpochMilliseconds returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        return Ok(result);
                    }
                    "__tyrus_temporal_instant_toString" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `instantToString` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let instant =
                            self.emit_expr_as(&args[0], &Type::Named("Instant".to_string()))?;
                        let instant_type = self.llvm_type(&Type::Named("Instant".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self
                            .builder
                            .build_alloca(instant_type, "temporal.instant.string.input")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_store(input_slot, instant)
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_instant_to_string",
                            &[pointer.into()],
                            Some(self.string_abi_type()),
                        );
                        let result = self
                            .builder
                            .build_call(function, &[input_slot.into()], "temporal.instant.string")
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: instantToString returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        self.record_owned_native_result(result, Type::Str);
                        return Ok(result);
                    }
                    "__tyrus_temporal_plainDate_from" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `plainDateFrom` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let input = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let date_type = self.llvm_type(&Type::Named("PlainDate".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let result_slot = self
                            .builder
                            .build_alloca(date_type, "temporal.date.from.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_date_from",
                            &[self.string_abi_type(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input.into(), result_slot.into()],
                                "temporal.plain_date.from",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(date_type, result_slot, "temporal.date.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDate_toString" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `plainDateToString` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let date =
                            self.emit_expr_as(&args[0], &Type::Named("PlainDate".to_string()))?;
                        let date_type = self.llvm_type(&Type::Named("PlainDate".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot =
                            self.native_value_slot(date_type, date, "temporal.date.string.input")?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_date_to_string",
                            &[pointer.into()],
                            Some(self.string_abi_type()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[input_slot.into()],
                                "temporal.plain_date.string",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: plainDateToString returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        self.record_owned_native_result(result, Type::Str);
                        return Ok(result);
                    }
                    "__tyrus_temporal_plainDate_equals" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainDateEquals` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let date_type = self.llvm_type(&Type::Named("PlainDate".to_string()));
                        let left =
                            self.emit_expr_as(&args[0], &Type::Named("PlainDate".to_string()))?;
                        let right =
                            self.emit_expr_as(&args[1], &Type::Named("PlainDate".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let left_slot =
                            self.native_value_slot(date_type, left, "temporal.date.equals.left")?;
                        let right_slot =
                            self.native_value_slot(date_type, right, "temporal.date.equals.right")?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_date_equals",
                            &[pointer.into(), pointer.into()],
                            Some(self.context.bool_type().into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[left_slot.into(), right_slot.into()],
                                "temporal.plain_date.equals",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: plainDateEquals returned no value".to_string()
                            })?;
                        return Ok(result);
                    }
                    "__tyrus_temporal_plainDate_addDays" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainDateAddDays` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let date_type = self.llvm_type(&Type::Named("PlainDate".to_string()));
                        let date =
                            self.emit_expr_as(&args[0], &Type::Named("PlainDate".to_string()))?;
                        let days = self.emit_expr_as(&args[1], &Type::I64)?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot =
                            self.native_value_slot(date_type, date, "temporal.date.add.input")?;
                        let result_slot = self
                            .builder
                            .build_alloca(date_type, "temporal.date.add.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_date_add_days",
                            &[
                                pointer.into(),
                                self.context.i64_type().into(),
                                pointer.into(),
                            ],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), days.into(), result_slot.into()],
                                "temporal.plain_date.add_days",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(date_type, result_slot, "temporal.date.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDate_dayOfWeek"
                    | "__tyrus_temporal_plainDate_dayOfYear" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `{}` expects 1 argument, found {}",
                                if callee == "__tyrus_temporal_plainDate_dayOfWeek" {
                                    "plainDateDayOfWeek"
                                } else {
                                    "plainDateDayOfYear"
                                },
                                args.len()
                            ));
                        }
                        let date_type = self.llvm_type(&Type::Named("PlainDate".to_string()));
                        let date =
                            self.emit_expr_as(&args[0], &Type::Named("PlainDate".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot =
                            self.native_value_slot(date_type, date, "temporal.date.query.input")?;
                        let runtime_name = if callee == "__tyrus_temporal_plainDate_dayOfWeek" {
                            "tyrus_temporal_plain_date_day_of_week"
                        } else {
                            "tyrus_temporal_plain_date_day_of_year"
                        };
                        let function = self.declare_libc_fn(
                            runtime_name,
                            &[pointer.into()],
                            Some(self.context.i32_type().into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[input_slot.into()],
                                "temporal.plain_date.calendar_field",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: PlainDate calendar query returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        return Ok(result);
                    }
                    "__tyrus_temporal_plainDate_addMonths"
                    | "__tyrus_temporal_plainDate_addYears" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `{}` expects 2 arguments, found {}",
                                if callee == "__tyrus_temporal_plainDate_addMonths" {
                                    "plainDateAddMonths"
                                } else {
                                    "plainDateAddYears"
                                },
                                args.len()
                            ));
                        }
                        let date_type = self.llvm_type(&Type::Named("PlainDate".to_string()));
                        let date =
                            self.emit_expr_as(&args[0], &Type::Named("PlainDate".to_string()))?;
                        let amount = self.emit_expr_as(&args[1], &Type::I64)?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self.native_value_slot(
                            date_type,
                            date,
                            "temporal.date.calendar.input",
                        )?;
                        let result_slot = self
                            .builder
                            .build_alloca(date_type, "temporal.date.calendar.result")
                            .map_err(|error| error.to_string())?;
                        let runtime_name = if callee == "__tyrus_temporal_plainDate_addMonths" {
                            "tyrus_temporal_plain_date_add_months"
                        } else {
                            "tyrus_temporal_plain_date_add_years"
                        };
                        let function = self.declare_libc_fn(
                            runtime_name,
                            &[
                                pointer.into(),
                                self.context.i64_type().into(),
                                pointer.into(),
                            ],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), amount.into(), result_slot.into()],
                                "temporal.plain_date.add_calendar_units",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(date_type, result_slot, "temporal.date.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDate_daysUntil" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainDateDaysUntil` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let date_type = self.llvm_type(&Type::Named("PlainDate".to_string()));
                        let start =
                            self.emit_expr_as(&args[0], &Type::Named("PlainDate".to_string()))?;
                        let end =
                            self.emit_expr_as(&args[1], &Type::Named("PlainDate".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let start_slot =
                            self.native_value_slot(date_type, start, "temporal.date.until.start")?;
                        let end_slot =
                            self.native_value_slot(date_type, end, "temporal.date.until.end")?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_date_days_until",
                            &[pointer.into(), pointer.into()],
                            Some(self.context.i64_type().into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[start_slot.into(), end_slot.into()],
                                "temporal.plain_date.days_until",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: plainDateDaysUntil returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        return Ok(result);
                    }
                    "__tyrus_temporal_plainTime_from" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `plainTimeFrom` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let input = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let time_type = self.llvm_type(&Type::Named("PlainTime".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let result_slot = self
                            .builder
                            .build_alloca(time_type, "temporal.time.from.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_time_from",
                            &[self.string_abi_type(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input.into(), result_slot.into()],
                                "temporal.plain_time.from",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(time_type, result_slot, "temporal.time.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainTime_toString" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `plainTimeToString` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let time =
                            self.emit_expr_as(&args[0], &Type::Named("PlainTime".to_string()))?;
                        let time_type = self.llvm_type(&Type::Named("PlainTime".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot =
                            self.native_value_slot(time_type, time, "temporal.time.string.input")?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_time_to_string",
                            &[pointer.into()],
                            Some(self.string_abi_type()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[input_slot.into()],
                                "temporal.plain_time.string",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: plainTimeToString returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        self.record_owned_native_result(result, Type::Str);
                        return Ok(result);
                    }
                    "__tyrus_temporal_plainTime_equals" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainTimeEquals` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let time_type = self.llvm_type(&Type::Named("PlainTime".to_string()));
                        let left =
                            self.emit_expr_as(&args[0], &Type::Named("PlainTime".to_string()))?;
                        let right =
                            self.emit_expr_as(&args[1], &Type::Named("PlainTime".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let left_slot =
                            self.native_value_slot(time_type, left, "temporal.time.equals.left")?;
                        let right_slot =
                            self.native_value_slot(time_type, right, "temporal.time.equals.right")?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_time_equals",
                            &[pointer.into(), pointer.into()],
                            Some(self.context.bool_type().into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[left_slot.into(), right_slot.into()],
                                "temporal.plain_time.equals",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: plainTimeEquals returned no value".to_string()
                            })?;
                        return Ok(result);
                    }
                    "__tyrus_temporal_plainTime_addSeconds" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainTimeAddSeconds` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let time_type = self.llvm_type(&Type::Named("PlainTime".to_string()));
                        let time =
                            self.emit_expr_as(&args[0], &Type::Named("PlainTime".to_string()))?;
                        let seconds = self.emit_expr_as(&args[1], &Type::I64)?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot =
                            self.native_value_slot(time_type, time, "temporal.time.add.input")?;
                        let result_slot = self
                            .builder
                            .build_alloca(time_type, "temporal.time.add.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_time_add_seconds",
                            &[
                                pointer.into(),
                                self.context.i64_type().into(),
                                pointer.into(),
                            ],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), seconds.into(), result_slot.into()],
                                "temporal.plain_time.add_seconds",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(time_type, result_slot, "temporal.time.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainTime_secondsUntil" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainTimeSecondsUntil` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let time_type = self.llvm_type(&Type::Named("PlainTime".to_string()));
                        let start =
                            self.emit_expr_as(&args[0], &Type::Named("PlainTime".to_string()))?;
                        let end =
                            self.emit_expr_as(&args[1], &Type::Named("PlainTime".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let start_slot =
                            self.native_value_slot(time_type, start, "temporal.time.until.start")?;
                        let end_slot =
                            self.native_value_slot(time_type, end, "temporal.time.until.end")?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_time_seconds_until",
                            &[pointer.into(), pointer.into()],
                            Some(self.context.i64_type().into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[start_slot.into(), end_slot.into()],
                                "temporal.plain_time.seconds_until",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: plainTimeSecondsUntil returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        return Ok(result);
                    }
                    "__tyrus_temporal_plainTime_addNanoseconds" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainTimeAddNanoseconds` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let time_type = self.llvm_type(&Type::Named("PlainTime".to_string()));
                        let time =
                            self.emit_expr_as(&args[0], &Type::Named("PlainTime".to_string()))?;
                        let nanoseconds = self.emit_expr_as(&args[1], &Type::I64)?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot =
                            self.native_value_slot(time_type, time, "temporal.time.add_ns.input")?;
                        let result_slot = self
                            .builder
                            .build_alloca(time_type, "temporal.time.add_ns.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_time_add_nanoseconds",
                            &[
                                pointer.into(),
                                self.context.i64_type().into(),
                                pointer.into(),
                            ],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), nanoseconds.into(), result_slot.into()],
                                "temporal.plain_time.add_nanoseconds",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(time_type, result_slot, "temporal.time.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainTime_nanosecondsUntil" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `plainTimeNanosecondsUntil` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let time_type = self.llvm_type(&Type::Named("PlainTime".to_string()));
                        let start =
                            self.emit_expr_as(&args[0], &Type::Named("PlainTime".to_string()))?;
                        let end =
                            self.emit_expr_as(&args[1], &Type::Named("PlainTime".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let start_slot = self.native_value_slot(
                            time_type,
                            start,
                            "temporal.time.until_ns.start",
                        )?;
                        let end_slot =
                            self.native_value_slot(time_type, end, "temporal.time.until_ns.end")?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_plain_time_nanoseconds_until",
                            &[pointer.into(), pointer.into()],
                            Some(self.context.i64_type().into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[start_slot.into(), end_slot.into()],
                                "temporal.plain_time.nanoseconds_until",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: plainTimeNanosecondsUntil returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        return Ok(result);
                    }
                    "__tyrus_temporal_duration_fromFields" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `durationFromFields` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let duration_type = self.llvm_type(&Type::Named("Duration".to_string()));
                        let duration =
                            self.emit_expr_as(&args[0], &Type::Named("Duration".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self.native_value_slot(
                            duration_type,
                            duration,
                            "temporal.duration.fields.input",
                        )?;
                        let result_slot = self
                            .builder
                            .build_alloca(duration_type, "temporal.duration.fields.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_duration_from_fields",
                            &[pointer.into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), result_slot.into()],
                                "temporal.duration.from_fields",
                            )
                            .map_err(|error| error.to_string())?;
                        return self
                            .builder
                            .build_load(duration_type, result_slot, "temporal.duration.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_duration_total" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `durationTotal` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let duration_type = self.llvm_type(&Type::Named("Duration".to_string()));
                        let duration =
                            self.emit_expr_as(&args[0], &Type::Named("Duration".to_string()))?;
                        let unit = self.emit_expr_as(&args[1], &Type::Str)?.into_struct_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self.native_value_slot(
                            duration_type,
                            duration,
                            "temporal.duration.total.input",
                        )?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_duration_total",
                            &[pointer.into(), self.string_abi_type()],
                            Some(self.context.i64_type().into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                function,
                                &[input_slot.into(), unit.into()],
                                "temporal.duration.total",
                            )
                            .map_err(|error| error.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or_else(|| {
                                "internal: durationTotal returned no value".to_string()
                            })?;
                        self.guard_temporal_runtime_error()?;
                        return Ok(result);
                    }
                    "__tyrus_temporal_duration_round" => {
                        if args.len() != 5 {
                            return Err(format!(
                                "error: `durationRound` expects 5 arguments, found {}",
                                args.len()
                            ));
                        }
                        let duration_type = self.llvm_type(&Type::Named("Duration".to_string()));
                        let date_type = self.llvm_type(&Type::Named("PlainDate".to_string()));
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let duration =
                            self.emit_expr_as(&args[0], &Type::Named("Duration".to_string()))?;
                        let unit = self.emit_expr_as(&args[1], &Type::Str)?;
                        let increment = self.emit_expr_as(&args[2], &Type::I64)?;
                        let mode = self.emit_expr_as(&args[3], &Type::Str)?;
                        let relative_to =
                            self.emit_expr_as(&args[4], &Type::Named("PlainDate".to_string()))?;
                        let duration_slot = self.native_value_slot(
                            duration_type,
                            duration,
                            "temporal.duration.round.input",
                        )?;
                        let relative_slot = self.native_value_slot(
                            date_type,
                            relative_to,
                            "temporal.duration.round.relative",
                        )?;
                        let function = self.declare_libc_fn(
                            "tyrus_temporal_duration_round",
                            &[
                                pointer.into(),
                                pointer.into(),
                                self.context.i64_type().into(),
                                pointer.into(),
                                pointer.into(),
                                pointer.into(),
                            ],
                            None,
                        );
                        let result_slot = self
                            .builder
                            .build_alloca(duration_type, "temporal.duration.round.result")
                            .map_err(|error| error.to_string())?;
                        self.builder
                            .build_call(
                                function,
                                &[
                                    duration_slot.into(),
                                    unit.into(),
                                    increment.into(),
                                    mode.into(),
                                    relative_slot.into(),
                                    result_slot.into(),
                                ],
                                "temporal.duration.round",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(duration_type, result_slot, "temporal.duration.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_temporal_plainDate_addDuration"
                    | "__tyrus_temporal_plainTime_addDuration" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `{}` expects 2 arguments, found {}",
                                if callee == "__tyrus_temporal_plainDate_addDuration" {
                                    "plainDateAddDuration"
                                } else {
                                    "plainTimeAddDuration"
                                },
                                args.len()
                            ));
                        }
                        let name = if callee == "__tyrus_temporal_plainDate_addDuration" {
                            "PlainDate"
                        } else {
                            "PlainTime"
                        };
                        let runtime_name = if callee == "__tyrus_temporal_plainDate_addDuration" {
                            "tyrus_temporal_plain_date_add_duration"
                        } else {
                            "tyrus_temporal_plain_time_add_duration"
                        };
                        let value_type = self.llvm_type(&Type::Named(name.to_string()));
                        let duration_type = self.llvm_type(&Type::Named("Duration".to_string()));
                        let value = self.emit_expr_as(&args[0], &Type::Named(name.to_string()))?;
                        let duration =
                            self.emit_expr_as(&args[1], &Type::Named("Duration".to_string()))?;
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let input_slot = self.native_value_slot(
                            value_type,
                            value,
                            "temporal.add_duration.input",
                        )?;
                        let duration_slot = self.native_value_slot(
                            duration_type,
                            duration,
                            "temporal.add_duration.value",
                        )?;
                        let result_slot = self
                            .builder
                            .build_alloca(value_type, "temporal.add_duration.result")
                            .map_err(|error| error.to_string())?;
                        let function = self.declare_libc_fn(
                            runtime_name,
                            &[pointer.into(), pointer.into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[input_slot.into(), duration_slot.into(), result_slot.into()],
                                "temporal.add_duration",
                            )
                            .map_err(|error| error.to_string())?;
                        self.guard_temporal_runtime_error()?;
                        return self
                            .builder
                            .build_load(value_type, result_slot, "temporal.value")
                            .map_err(|error| error.to_string());
                    }
                    "__tyrus_os_isDarkMode"
                    | "__tyrus_os_isScreenLocked"
                    | "__tyrus_os_isSessionLocked" => {
                        let c_fn_name = match callee.as_str() {
                            "__tyrus_os_isDarkMode" => "tyrus_os_is_dark_mode",
                            "__tyrus_os_isScreenLocked" => "tyrus_os_is_screen_locked",
                            _ => "tyrus_os_is_session_locked",
                        };
                        let fn_val = self.declare_libc_fn(
                            c_fn_name,
                            &[],
                            Some(self.context.bool_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[], "os.bool")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "__tyrus_os_terminalSize" => {
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_os_terminal_size",
                            &[],
                            Some(pointer.into()),
                        );
                        let result = self
                            .builder
                            .build_call(fn_val, &[], "os.terminalSize")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap();
                        self.record_owned_native_result(
                            result,
                            Type::Optional(Box::new(Type::Tuple(vec![Type::U16, Type::U16]))),
                        );
                        return Ok(result);
                    }
                    "__tyrus_os_preventSleep" | "__tyrus_os_allowSleep" => {
                        let c_fn_name = if callee == "__tyrus_os_preventSleep" {
                            "tyrus_os_prevent_sleep"
                        } else {
                            "tyrus_os_allow_sleep"
                        };
                        let fn_val = self.declare_libc_fn(
                            c_fn_name,
                            &[],
                            Some(self.context.bool_type().into()),
                        );
                        self.builder.build_call(fn_val, &[], "os.result").unwrap();
                        self.guard_os_runtime_error()?;
                        return Ok(self.context.i32_type().const_zero().into());
                    }
                    "__tyrus_os_systemFonts" => {
                        let array_ty = self
                            .llvm_type(&Type::Array(Box::new(Type::Named("FontInfo".to_string()))));
                        let slot = self
                            .builder
                            .build_alloca(array_ty, "os.systemFonts")
                            .unwrap();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val =
                            self.declare_libc_fn("tyrus_os_system_fonts", &[pointer.into()], None);
                        self.builder.build_call(fn_val, &[slot.into()], "").unwrap();
                        let result = self
                            .builder
                            .build_load(array_ty, slot, "os.systemFonts.value")
                            .unwrap();
                        self.record_owned_native_result(
                            result,
                            Type::Array(Box::new(Type::Named("FontInfo".to_string()))),
                        );
                        return Ok(result);
                    }
                    "__tyrus_os_accessibleColorContrast" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `accessibleColorContrast` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let color_type = Type::Named("Color".to_string());
                        let color_llvm_type = self.llvm_type(&color_type);
                        let fg = self.emit_expr_as(&args[0], &color_type)?;
                        let fg_slot = self
                            .builder
                            .build_alloca(color_llvm_type, "os.accessibleColorContrast.fg")
                            .unwrap();
                        self.builder.build_store(fg_slot, fg).unwrap();
                        let bg = self.emit_expr_as(&args[1], &color_type)?;
                        let bg_slot = self
                            .builder
                            .build_alloca(color_llvm_type, "os.accessibleColorContrast.bg")
                            .unwrap();
                        self.builder.build_store(bg_slot, bg).unwrap();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_os_accessible_color_contrast",
                            &[pointer.into(), pointer.into()],
                            Some(self.context.bool_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                fn_val,
                                &[fg_slot.into(), bg_slot.into()],
                                "os.accessibleColorContrast",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "__tyrus_os_hasCapability" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `hasCapability` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let capability = self
                            .emit_expr_as(&args[0], &Type::Named("SystemCapability".to_string()))?
                            .into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_os_has_capability",
                            &[self.context.i32_type().into()],
                            Some(self.context.bool_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[capability.into()], "os.hasCapability")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_abs" | "tyrus_math_sign" | "tyrus_math_sqrt"
                    | "tyrus_math_cbrt" | "tyrus_math_floor" | "tyrus_math_ceil"
                    | "tyrus_math_trunc" | "tyrus_math_round" | "tyrus_math_sin"
                    | "tyrus_math_cos" | "tyrus_math_tan" | "tyrus_math_asin"
                    | "tyrus_math_acos" | "tyrus_math_atan" | "tyrus_math_sinh"
                    | "tyrus_math_cosh" | "tyrus_math_tanh" | "tyrus_math_exp"
                    | "tyrus_math_log" | "tyrus_math_log10" | "tyrus_math_log2" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `{}` expects 1 argument, found {}",
                                callee.strip_prefix("tyrus_math_").unwrap(),
                                args.len()
                            ));
                        }
                        let x = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            callee,
                            &[self.context.f64_type().into()],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[x.into()], callee)
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_atan2" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `atan2` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let y = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let x = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_atan2",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[y.into(), x.into()], "math.atan2")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_pow" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `pow` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let base = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let exp = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_pow",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[base.into(), exp.into()], "math.pow")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_max" | "tyrus_math_min" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `{}` expects 2 arguments, found {}",
                                callee.strip_prefix("tyrus_math_").unwrap(),
                                args.len()
                            ));
                        }
                        let a = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let b = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            callee,
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[a.into(), b.into()], callee)
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_imul" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `imul` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let a = self.emit_expr_as(&args[0], &Type::I32)?.into_int_value();
                        let b = self.emit_expr_as(&args[1], &Type::I32)?.into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_imul",
                            &[
                                self.context.i32_type().into(),
                                self.context.i32_type().into(),
                            ],
                            Some(self.context.i32_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[a.into(), b.into()], "math.imul")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_clz32" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `clz32` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let x = self.emit_expr_as(&args[0], &Type::I32)?.into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_clz32",
                            &[self.context.i32_type().into()],
                            Some(self.context.i32_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[x.into()], "math.clz32")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_approx_equal" => {
                        if !(2..=3).contains(&args.len()) {
                            return Err(format!(
                                "error: `approxEqual` expects 2 or 3 arguments, found {}",
                                args.len()
                            ));
                        }
                        let a = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let b = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let tolerance_ptr = if args.len() == 3 {
                            let slot = self
                                .builder
                                .build_alloca(self.context.f64_type(), "math.approxEqual.tolerance")
                                .unwrap();
                            let tolerance = self.emit_expr_as(&args[2], &Type::F64)?;
                            self.builder.build_store(slot, tolerance).unwrap();
                            slot.into()
                        } else {
                            self.context
                                .ptr_type(inkwell::AddressSpace::default())
                                .const_null()
                                .into()
                        };
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_approx_equal",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                                self.context
                                    .ptr_type(inkwell::AddressSpace::default())
                                    .into(),
                            ],
                            Some(self.context.bool_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                fn_val,
                                &[a.into(), b.into(), tolerance_ptr],
                                "math.approxEqual",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_clamp" => {
                        if args.len() != 3 {
                            return Err(format!(
                                "error: `clamp` expects 3 arguments, found {}",
                                args.len()
                            ));
                        }
                        let value = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let min = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let max = self.emit_expr_as(&args[2], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_clamp",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                fn_val,
                                &[value.into(), min.into(), max.into()],
                                "math.clamp",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_clamp_min" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `clampMin` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let value = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let min = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_clamp_min",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[value.into(), min.into()], "math.clampMin")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_clamp_max" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `clampMax` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let value = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let max = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_clamp_max",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[value.into(), max.into()], "math.clampMax")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_lerp" => {
                        if args.len() != 3 {
                            return Err(format!(
                                "error: `lerp` expects 3 arguments, found {}",
                                args.len()
                            ));
                        }
                        let start = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let end = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let amount = self.emit_expr_as(&args[2], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_lerp",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                fn_val,
                                &[start.into(), end.into(), amount.into()],
                                "math.lerp",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_inverse_lerp" => {
                        if args.len() != 3 {
                            return Err(format!(
                                "error: `inverseLerp` expects 3 arguments, found {}",
                                args.len()
                            ));
                        }
                        let start = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let end = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let value = self.emit_expr_as(&args[2], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_inverse_lerp",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                fn_val,
                                &[start.into(), end.into(), value.into()],
                                "math.inverseLerp",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_remap" => {
                        if args.len() != 5 {
                            return Err(format!(
                                "error: `remap` expects 5 arguments, found {}",
                                args.len()
                            ));
                        }
                        let value = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let in_min = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let in_max = self.emit_expr_as(&args[2], &Type::F64)?.into_float_value();
                        let out_min = self.emit_expr_as(&args[3], &Type::F64)?.into_float_value();
                        let out_max = self.emit_expr_as(&args[4], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_remap",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                fn_val,
                                &[
                                    value.into(),
                                    in_min.into(),
                                    in_max.into(),
                                    out_min.into(),
                                    out_max.into(),
                                ],
                                "math.remap",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_deg_to_rad" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `degToRad` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let degrees = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_deg_to_rad",
                            &[self.context.f64_type().into()],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[degrees.into()], "math.degToRad")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_rad_to_deg" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `radToDeg` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let radians = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_rad_to_deg",
                            &[self.context.f64_type().into()],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[radians.into()], "math.radToDeg")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_gcd" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `gcd` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let a = self.emit_expr_as(&args[0], &Type::U32)?.into_int_value();
                        let b = self.emit_expr_as(&args[1], &Type::U32)?.into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_gcd",
                            &[
                                self.context.i32_type().into(),
                                self.context.i32_type().into(),
                            ],
                            Some(self.context.i32_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[a.into(), b.into()], "math.gcd")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_lcm" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `lcm` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let a = self.emit_expr_as(&args[0], &Type::U32)?.into_int_value();
                        let b = self.emit_expr_as(&args[1], &Type::U32)?.into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_lcm",
                            &[
                                self.context.i32_type().into(),
                                self.context.i32_type().into(),
                            ],
                            Some(self.context.i32_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[a.into(), b.into()], "math.lcm")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_random_range" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `randomRange` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let min = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let max = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_random_range",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[min.into(), max.into()], "math.randomRange")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_smoothstep" => {
                        if args.len() != 3 {
                            return Err(format!(
                                "error: `smoothstep` expects 3 arguments, found {}",
                                args.len()
                            ));
                        }
                        let edge0 = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let edge1 = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let x = self.emit_expr_as(&args[2], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_smoothstep",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                fn_val,
                                &[edge0.into(), edge1.into(), x.into()],
                                "math.smoothstep",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_round_to" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `roundTo` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let x = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let decimals = self.emit_expr_as(&args[1], &Type::I32)?.into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_round_to",
                            &[
                                self.context.f64_type().into(),
                                self.context.i32_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[x.into(), decimals.into()], "math.roundTo")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_mean"
                    | "tyrus_math_median"
                    | "tyrus_math_mode"
                    | "tyrus_math_variance"
                    | "tyrus_math_std_dev" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `{}` expects 1 argument, found {}",
                                callee.strip_prefix("tyrus_math_").unwrap(),
                                args.len()
                            ));
                        }
                        let array = self
                            .emit_expr_as(&args[0], &Type::Array(Box::new(Type::F64)))?
                            .into_struct_value();
                        let fn_name = callee.strip_prefix("tyrus_math_").unwrap();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "math.array.data")
                            .unwrap();
                        let length = self
                            .builder
                            .build_extract_value(array, 1, "math.array.len")
                            .unwrap();
                        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            callee,
                            &[ptr_ty.into(), self.usize_type().into()],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                fn_val,
                                &[data.into(), length.into()],
                                format!("math.{fn_name}").as_str(),
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_percentile" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `percentile` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let p = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let array = self
                            .emit_expr_as(&args[1], &Type::Array(Box::new(Type::F64)))?
                            .into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "math.array.data")
                            .unwrap();
                        let length = self
                            .builder
                            .build_extract_value(array, 1, "math.array.len")
                            .unwrap();
                        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_percentile",
                            &[
                                self.context.f64_type().into(),
                                ptr_ty.into(),
                                self.usize_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(
                                fn_val,
                                &[p.into(), data.into(), length.into()],
                                "math.percentile",
                            )
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_factorial"
                    | "tyrus_math_permutation"
                    | "tyrus_math_combination" => {
                        let (arg1, arg2) = match args.len() {
                            1 => (
                                self.emit_expr_as(&args[0], &Type::U128)?.into_int_value(),
                                None,
                            ),
                            2 => (
                                self.emit_expr_as(&args[0], &Type::U128)?.into_int_value(),
                                Some(self.emit_expr_as(&args[1], &Type::U128)?.into_int_value()),
                            ),
                            _ => {
                                return Err(format!(
                                    "error: `{}` expects 1 or 2 arguments, found {}",
                                    callee.strip_prefix("tyrus_math_").unwrap(),
                                    args.len()
                                ));
                            }
                        };
                        let fn_name = callee.strip_prefix("tyrus_math_").unwrap();
                        let mut param_types = vec![self.context.i128_type().into()];
                        if arg2.is_some() {
                            param_types.push(self.context.i128_type().into());
                        }
                        let fn_val = self.declare_libc_fn(
                            callee,
                            &param_types,
                            Some(self.context.i128_type().into()),
                        );
                        let mut call_args = vec![arg1.into()];
                        if let Some(arg2) = arg2 {
                            call_args.push(arg2.into());
                        }
                        return Ok(self
                            .builder
                            .build_call(fn_val, &call_args, format!("math.{fn_name}").as_str())
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_is_prime" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `isPrime` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let n = self.emit_expr_as(&args[0], &Type::U64)?.into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_is_prime",
                            &[self.context.i64_type().into()],
                            Some(self.context.bool_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[n.into()], "math.isPrime")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_next_prime" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `nextPrime` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let n = self.emit_expr_as(&args[0], &Type::U64)?.into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_next_prime",
                            &[self.context.i64_type().into()],
                            Some(self.context.i64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[n.into()], "math.nextPrime")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_prime_factors" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `primeFactors` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let n = self.emit_expr_as(&args[0], &Type::U64)?.into_int_value();
                        let array_ty = self.llvm_type(&Type::Array(Box::new(Type::U64)));
                        let slot = self
                            .builder
                            .build_alloca(array_ty, "math.primeFactors.slot")
                            .unwrap();
                        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_prime_factors",
                            &[self.context.i64_type().into(), ptr_ty.into()],
                            None,
                        );
                        self.builder
                            .build_call(fn_val, &[n.into(), slot.into()], "math.primeFactors.call")
                            .unwrap();
                        let value = self
                            .builder
                            .build_load(array_ty, slot, "math.primeFactors")
                            .unwrap();
                        self.record_owned_native_result(value, Type::Array(Box::new(Type::U64)));
                        return Ok(value);
                    }
                    "tyrus_math_fibonacci" => {
                        if args.len() != 1 {
                            return Err(format!(
                                "error: `fibonacci` expects 1 argument, found {}",
                                args.len()
                            ));
                        }
                        let n = self.emit_expr_as(&args[0], &Type::U64)?.into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_fibonacci",
                            &[self.context.i64_type().into()],
                            Some(self.context.i64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[n.into()], "math.fibonacci")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_hypot" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `hypot` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let x = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let y = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_hypot",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[x.into(), y.into()], "math.hypot")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_copysign" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `copysign` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let x = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let y = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_copysign",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[x.into(), y.into()], "math.copysign")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_fmod" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `fmod` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let x = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let y = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_fmod",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[x.into(), y.into()], "math.fmod")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_log_base" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `logBase` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let x = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let base = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_log_base",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[x.into(), base.into()], "math.logBase")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_powi" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `powi` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let x = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let exp = self.emit_expr_as(&args[1], &Type::I32)?.into_int_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_powi",
                            &[
                                self.context.f64_type().into(),
                                self.context.i32_type().into(),
                            ],
                            Some(self.context.f64_type().into()),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[x.into(), exp.into()], "math.powi")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_to_polar" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `toPolar` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let x = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let y = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_to_polar",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.llvm_type(&Type::Tuple(vec![Type::F64, Type::F64]))),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[x.into(), y.into()], "math.toPolar")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    "tyrus_math_to_cartesian" => {
                        if args.len() != 2 {
                            return Err(format!(
                                "error: `toCartesian` expects 2 arguments, found {}",
                                args.len()
                            ));
                        }
                        let r = self.emit_expr_as(&args[0], &Type::F64)?.into_float_value();
                        let theta = self.emit_expr_as(&args[1], &Type::F64)?.into_float_value();
                        let fn_val = self.declare_libc_fn(
                            "tyrus_math_to_cartesian",
                            &[
                                self.context.f64_type().into(),
                                self.context.f64_type().into(),
                            ],
                            Some(self.llvm_type(&Type::Tuple(vec![Type::F64, Type::F64]))),
                        );
                        return Ok(self
                            .builder
                            .build_call(fn_val, &[r.into(), theta.into()], "math.toCartesian")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap());
                    }
                    tyrus_core::crypto::TIMING_SAFE_EQUAL_TARGET => {
                        return self.emit_crypto_runtime_call(callee, args);
                    }
                    tyrus_core::algorithm::UNION_FIND_NEW_TARGET => {
                        let elem_ty = type_args.first().cloned();
                        let result =
                            self.emit_algorithm_runtime_call(callee, args, elem_ty.as_ref(), None)?;
                        let uf_ty = Type::UnionFind(Box::new(elem_ty.unwrap_or(Type::Usize)));
                        self.record_owned_native_result(result, uf_ty);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::BINARY_HEAP_NEW_TARGET => {
                        let elem_ty = type_args.first().cloned();
                        let result =
                            self.emit_algorithm_runtime_call(callee, args, elem_ty.as_ref(), None)?;
                        let heap_ty = Type::BinaryHeap(Box::new(elem_ty.unwrap_or(Type::Unknown)));
                        self.record_owned_native_result(result, heap_ty);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::BINOMIAL_HEAP_NEW_TARGET => {
                        let elem_ty = type_args.first().cloned();
                        let result =
                            self.emit_algorithm_runtime_call(callee, args, elem_ty.as_ref(), None)?;
                        let heap_ty =
                            Type::BinomialHeap(Box::new(elem_ty.unwrap_or(Type::Unknown)));
                        self.record_owned_native_result(result, heap_ty);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::COUNTER_NEW_TARGET => {
                        let elem_ty = type_args.first().cloned();
                        let result =
                            self.emit_algorithm_runtime_call(callee, args, elem_ty.as_ref(), None)?;
                        let counter_ty = Type::Counter(Box::new(elem_ty.unwrap_or(Type::Unknown)));
                        self.record_owned_native_result(result, counter_ty);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::DEQUE_NEW_TARGET => {
                        let elem_ty = type_args.first().cloned();
                        let result =
                            self.emit_algorithm_runtime_call(callee, args, elem_ty.as_ref(), None)?;
                        let deque_ty = Type::Deque(Box::new(elem_ty.unwrap_or(Type::Unknown)));
                        self.record_owned_native_result(result, deque_ty);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::FENWICK_TREE_NEW_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        self.record_owned_native_result(result, Type::FenwickTree);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::BUBBLE_SORT_NEW_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        self.record_owned_native_result(result, Type::BubbleSort);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::SEGMENT_TREE_NEW_TARGET => {
                        if args.len() != 1 {
                            return Err("error: `SegmentTree` expects 1 argument".into());
                        }
                        let source = &args[0];
                        let array_ty = self.expr_type_hint(source).ok_or_else(|| {
                            "error: cannot infer source type of `SegmentTree`".to_string()
                        })?;
                        let Type::Array(element) = transparent_codegen_type(&array_ty) else {
                            return Err("error: `SegmentTree` requires an array argument".into());
                        };
                        let element = element.as_ref().clone();
                        let array = self
                            .emit_expr_as(source, &Type::Array(Box::new(element.clone())))?
                            .into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "segment_tree.data")
                            .unwrap()
                            .into_pointer_value();
                        let length = self
                            .builder
                            .build_extract_value(array, 1, "segment_tree.length")
                            .unwrap()
                            .into_int_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_segment_tree_new",
                            &[pointer.into(), self.usize_type().into()],
                            Some(pointer.into()),
                        );
                        let result = self
                            .builder
                            .build_call(fn_val, &[data.into(), length.into()], "segment_tree.new")
                            .map_err(|e| e.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or("error: segment_tree_new did not return a value")?;
                        self.record_owned_native_result(result, Type::SegmentTree);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::SPARSE_TABLE_NEW_TARGET => {
                        if args.len() != 1 {
                            return Err("error: `SparseTable` expects 1 argument".into());
                        }
                        let source = &args[0];
                        let array_ty = self.expr_type_hint(source).ok_or_else(|| {
                            "error: cannot infer source type of `SparseTable`".to_string()
                        })?;
                        let Type::Array(element) = transparent_codegen_type(&array_ty) else {
                            return Err("error: `SparseTable` requires an array argument".into());
                        };
                        let element = element.as_ref().clone();
                        let array = self
                            .emit_expr_as(source, &Type::Array(Box::new(element.clone())))?
                            .into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "sparse_table.data")
                            .unwrap()
                            .into_pointer_value();
                        let length = self
                            .builder
                            .build_extract_value(array, 1, "sparse_table.length")
                            .unwrap()
                            .into_int_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_sparse_table_new",
                            &[pointer.into(), self.usize_type().into()],
                            Some(pointer.into()),
                        );
                        let result = self
                            .builder
                            .build_call(fn_val, &[data.into(), length.into()], "sparse_table.new")
                            .map_err(|e| e.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or("error: sparse_table_new did not return a value")?;
                        self.record_owned_native_result(result, Type::SparseTable);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::SEGMENT_TREE_LAZY_NEW_TARGET => {
                        if args.len() != 1 {
                            return Err("error: `SegmentTreeLazy` expects 1 argument".into());
                        }
                        let source = &args[0];
                        let array_ty = self.expr_type_hint(source).ok_or_else(|| {
                            "error: cannot infer source type of `SegmentTreeLazy`".to_string()
                        })?;
                        let Type::Array(element) = transparent_codegen_type(&array_ty) else {
                            return Err(
                                "error: `SegmentTreeLazy` requires an array argument".into()
                            );
                        };
                        let element = element.as_ref().clone();
                        let array = self
                            .emit_expr_as(source, &Type::Array(Box::new(element.clone())))?
                            .into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "segment_tree_lazy.data")
                            .unwrap()
                            .into_pointer_value();
                        let length = self
                            .builder
                            .build_extract_value(array, 1, "segment_tree_lazy.length")
                            .unwrap()
                            .into_int_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_segment_tree_lazy_new",
                            &[pointer.into(), self.usize_type().into()],
                            Some(pointer.into()),
                        );
                        let result = self
                            .builder
                            .build_call(
                                fn_val,
                                &[data.into(), length.into()],
                                "segment_tree_lazy.new",
                            )
                            .map_err(|e| e.to_string())?
                            .try_as_basic_value()
                            .basic()
                            .ok_or("error: segment_tree_lazy_new did not return a value")?;
                        self.record_owned_native_result(result, Type::SegmentTreeLazy);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::BIT_SET_NEW_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        self.record_owned_native_result(result, Type::BitSet);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::TRIE_NEW_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        self.record_owned_native_result(result, Type::Trie);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::SUFFIX_TREE_NEW_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        self.record_owned_native_result(result, Type::SuffixTree);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::LCA_NEW_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        self.record_owned_native_result(result, Type::Lca);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::HLD_NEW_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        self.record_owned_native_result(result, Type::Hld);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::CENTROID_NEW_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        self.record_owned_native_result(result, Type::Centroid);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::BLOOM_FILTER_NEW_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        self.record_owned_native_result(result, Type::BloomFilter);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::SUFFIX_ARRAY_INFO_TARGET => {
                        if args.len() != 1 {
                            return Err("error: `suffixArrayInfo` expects 1 argument".into());
                        }
                        let text = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let data = self.string_data_ptr(text)?;
                        let length = self.string_byte_len(text)?;
                        let result_ty = Type::Named("SuffixArrayInfo".to_string());
                        let output = self
                            .builder
                            .build_alloca(self.llvm_type(&result_ty), "suffix_array.info.output")
                            .map_err(|e| e.to_string())?;
                        self.builder
                            .build_store(output, self.llvm_type(&result_ty).const_zero())
                            .map_err(|e| e.to_string())?;
                        let function = self.declare_libc_fn(
                            "tyrus_suffix_array_info",
                            &[pointer.into(), self.usize_type().into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                function,
                                &[data.into(), length.into(), output.into()],
                                "suffix_array.info.call",
                            )
                            .map_err(|e| e.to_string())?;
                        let result = self
                            .builder
                            .build_load(
                                self.llvm_type(&result_ty),
                                output,
                                "suffix_array.info.result",
                            )
                            .map_err(|e| e.to_string())?;
                        self.record_owned_native_result(result, result_ty);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::SUFFIX_ARRAY_TARGET => {
                        if args.len() != 1 {
                            return Err("error: `suffixArray` expects 1 argument".into());
                        }
                        let s = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                        let data = self.string_data_ptr(s)?;
                        let length = self.string_byte_len(s)?;
                        let array_ty = Type::Array(Box::new(Type::Usize));
                        let output = self
                            .builder
                            .build_alloca(self.llvm_type(&array_ty), "suffix_array.output")
                            .unwrap();
                        self.builder
                            .build_store(output, self.llvm_type(&array_ty).const_zero())
                            .unwrap();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let fn_val = self.declare_libc_fn(
                            "tyrus_suffix_array",
                            &[pointer.into(), self.usize_type().into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                fn_val,
                                &[data.into(), length.into(), output.into()],
                                "suffix_array",
                            )
                            .map_err(|e| e.to_string())?;
                        let result = self
                            .builder
                            .build_load(self.llvm_type(&array_ty), output, "suffix_array.result")
                            .map_err(|e| e.to_string())?;
                        self.record_owned_native_result(result, array_ty);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::LINKED_LIST_NEW_TARGET => {
                        let elem_ty = type_args.first().cloned();
                        let result =
                            self.emit_algorithm_runtime_call(callee, args, elem_ty.as_ref(), None)?;
                        let ll_ty = Type::LinkedList(Box::new(elem_ty.unwrap_or(Type::Unknown)));
                        self.record_owned_native_result(result, ll_ty);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::DOUBLE_LINKED_LIST_NEW_TARGET => {
                        let elem_ty = type_args.first().cloned();
                        let result =
                            self.emit_algorithm_runtime_call(callee, args, elem_ty.as_ref(), None)?;
                        let dll_ty =
                            Type::DoubleLinkedList(Box::new(elem_ty.unwrap_or(Type::Unknown)));
                        self.record_owned_native_result(result, dll_ty);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::AVL_TREE_NEW_TARGET
                    | tyrus_core::algorithm::RED_BLACK_TREE_NEW_TARGET
                    | tyrus_core::algorithm::SPLAY_TREE_NEW_TARGET
                    | tyrus_core::algorithm::TREAP_NEW_TARGET => {
                        let elem_ty = type_args.first().cloned();
                        let result =
                            self.emit_algorithm_runtime_call(callee, args, elem_ty.as_ref(), None)?;
                        let tree_ty = match callee.as_str() {
                            tyrus_core::algorithm::AVL_TREE_NEW_TARGET => {
                                Type::AvlTree(Box::new(elem_ty.unwrap_or(Type::Unknown)))
                            }
                            tyrus_core::algorithm::RED_BLACK_TREE_NEW_TARGET => {
                                Type::RedBlackTree(Box::new(elem_ty.unwrap_or(Type::Unknown)))
                            }
                            tyrus_core::algorithm::SPLAY_TREE_NEW_TARGET => {
                                Type::SplayTree(Box::new(elem_ty.unwrap_or(Type::Unknown)))
                            }
                            _ => Type::Treap(Box::new(elem_ty.unwrap_or(Type::Unknown))),
                        };
                        self.record_owned_native_result(result, tree_ty);
                        return Ok(result);
                    }
                    tyrus_core::algorithm::SORTED_SET_NEW_TARGET => {
                        let elem_ty = type_args.first().cloned();
                        let result =
                            self.emit_algorithm_runtime_call(callee, args, elem_ty.as_ref(), None)?;
                        self.record_owned_native_result(
                            result,
                            Type::SortedSet(Box::new(elem_ty.unwrap_or(Type::Unknown))),
                        );
                        return Ok(result);
                    }
                    tyrus_core::algorithm::SKIP_LIST_NEW_TARGET => {
                        let elem_ty = type_args.first().cloned();
                        let result =
                            self.emit_algorithm_runtime_call(callee, args, elem_ty.as_ref(), None)?;
                        self.record_owned_native_result(
                            result,
                            Type::SkipList(Box::new(elem_ty.unwrap_or(Type::Unknown))),
                        );
                        return Ok(result);
                    }
                    tyrus_core::algorithm::SORTED_MAP_NEW_TARGET => {
                        let key_ty = type_args.first().cloned();
                        let value_ty = type_args.get(1).cloned();
                        let result = self.emit_algorithm_runtime_call(
                            callee,
                            args,
                            key_ty.as_ref(),
                            value_ty.as_ref(),
                        )?;
                        self.record_owned_native_result(
                            result,
                            Type::SortedMap(
                                Box::new(key_ty.unwrap_or(Type::Unknown)),
                                Box::new(value_ty.unwrap_or(Type::Unknown)),
                            ),
                        );
                        return Ok(result);
                    }
                    tyrus_core::algorithm::GRAPH_NEW_TARGET => {
                        let node_ty = type_args.first().cloned();
                        let weight_ty = type_args.get(1).cloned();
                        let result = self.emit_algorithm_runtime_call(
                            callee,
                            args,
                            node_ty.as_ref(),
                            weight_ty.as_ref(),
                        )?;
                        self.record_owned_native_result(
                            result,
                            Type::Graph(
                                Box::new(node_ty.unwrap_or(Type::Unknown)),
                                Box::new(weight_ty.unwrap_or(Type::Unknown)),
                            ),
                        );
                        return Ok(result);
                    }
                    tyrus_core::algorithm::BFS_TARGET
                    | tyrus_core::algorithm::DFS_TARGET
                    | tyrus_core::algorithm::BFS_INFO_TARGET
                    | tyrus_core::algorithm::DFS_INFO_TARGET
                    | tyrus_core::algorithm::IDDFS_INFO_TARGET
                    | tyrus_core::algorithm::IDDFS_TARGET
                    | tyrus_core::algorithm::DIJKSTRA_TARGET
                    | tyrus_core::algorithm::DIJKSTRA_INFO_TARGET
                    | tyrus_core::algorithm::A_STAR_TARGET
                    | tyrus_core::algorithm::A_STAR_INFO_TARGET
                    | tyrus_core::algorithm::BELLMAN_FORD_TARGET
                    | tyrus_core::algorithm::BELLMAN_FORD_INFO_TARGET
                    | tyrus_core::algorithm::FLOYD_WARSHALL_TARGET
                    | tyrus_core::algorithm::FLOYD_WARSHALL_INFO_TARGET
                    | tyrus_core::algorithm::SPFA_TARGET
                    | tyrus_core::algorithm::SPFA_INFO_TARGET
                    | tyrus_core::algorithm::JOHNSON_TARGET
                    | tyrus_core::algorithm::JOHNSON_INFO_TARGET
                    | tyrus_core::algorithm::KRUSKAL_TARGET
                    | tyrus_core::algorithm::KRUSKAL_INFO_TARGET
                    | tyrus_core::algorithm::PRIM_TARGET
                    | tyrus_core::algorithm::PRIM_INFO_TARGET
                    | tyrus_core::algorithm::BORUVKA_TARGET
                    | tyrus_core::algorithm::BORUVKA_INFO_TARGET
                    | tyrus_core::algorithm::STEINER_TREE_TARGET
                    | tyrus_core::algorithm::STEINER_TREE_INFO_TARGET
                    | tyrus_core::algorithm::EDMONDS_KARP_TARGET
                    | tyrus_core::algorithm::DINIC_TARGET
                    | tyrus_core::algorithm::PUSH_RELABEL_TARGET
                    | tyrus_core::algorithm::MIN_CUT_TARGET
                    | tyrus_core::algorithm::MIN_COST_MAX_FLOW_TARGET
                    | tyrus_core::algorithm::EDMONDS_KARP_INFO_TARGET
                    | tyrus_core::algorithm::DINIC_INFO_TARGET
                    | tyrus_core::algorithm::PUSH_RELABEL_INFO_TARGET
                    | tyrus_core::algorithm::MIN_CUT_INFO_TARGET
                    | tyrus_core::algorithm::MIN_COST_MAX_FLOW_INFO_TARGET
                    | tyrus_core::algorithm::TOPOLOGICAL_KAHN_TARGET
                    | tyrus_core::algorithm::TOPOLOGICAL_DFS_TARGET
                    | tyrus_core::algorithm::TOPOLOGICAL_KAHN_INFO_TARGET
                    | tyrus_core::algorithm::TOPOLOGICAL_DFS_INFO_TARGET
                    | tyrus_core::algorithm::TARJAN_SCC_INFO_TARGET
                    | tyrus_core::algorithm::KOSARAJU_SCC_INFO_TARGET
                    | tyrus_core::algorithm::FLEURY_EULERIAN_INFO_TARGET
                    | tyrus_core::algorithm::HIERHOLZER_EULERIAN_INFO_TARGET
                    | tyrus_core::algorithm::FIND_BRIDGES_INFO_TARGET
                    | tyrus_core::algorithm::FIND_CUT_VERTICES_INFO_TARGET
                    | tyrus_core::algorithm::BICONNECTED_COMPONENTS_INFO_TARGET
                    | tyrus_core::algorithm::EDMONDS_BLOSSOM_INFO_TARGET
                    | tyrus_core::algorithm::HUNGARIAN_INFO_TARGET
                    | tyrus_core::algorithm::TARJAN_SCC_TARGET
                    | tyrus_core::algorithm::KOSARAJU_SCC_TARGET
                    | tyrus_core::algorithm::FLEURY_EULERIAN_TARGET
                    | tyrus_core::algorithm::HIERHOLZER_EULERIAN_TARGET
                    | tyrus_core::algorithm::FIND_BRIDGES_TARGET
                    | tyrus_core::algorithm::FIND_CUT_VERTICES_TARGET
                    | tyrus_core::algorithm::BICONNECTED_COMPONENTS_TARGET
                    | tyrus_core::algorithm::EDMONDS_BLOSSOM_TARGET
                    | tyrus_core::algorithm::HUNGARIAN_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        return Ok(result);
                    }
                    tyrus_core::algorithm::MERGE_SORT_TARGET
                    | tyrus_core::algorithm::QUICK_SORT_TARGET
                    | tyrus_core::algorithm::HEAP_SORT_TARGET
                    | tyrus_core::algorithm::COUNTING_SORT_TARGET
                    | tyrus_core::algorithm::RADIX_SORT_TARGET
                    | tyrus_core::algorithm::BUCKET_SORT_TARGET
                    | tyrus_core::algorithm::TIM_SORT_TARGET
                    | tyrus_core::algorithm::INSERTION_SORT_TARGET
                    | tyrus_core::algorithm::SHELL_SORT_TARGET
                    | tyrus_core::algorithm::SELECTION_SORT_TARGET
                    | tyrus_core::algorithm::BUBBLE_SORT_TARGET
                    | tyrus_core::algorithm::BUBBLE_SORT_INFO_TARGET
                    | tyrus_core::algorithm::QUICKSELECT_INFO_TARGET
                    | tyrus_core::algorithm::BINARY_SEARCH_INFO_TARGET
                    | tyrus_core::algorithm::INTERPOLATION_SEARCH_INFO_TARGET
                    | tyrus_core::algorithm::EXPONENTIAL_SEARCH_INFO_TARGET
                    | tyrus_core::algorithm::SHAKER_SORT_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        return Ok(result);
                    }
                    tyrus_core::algorithm::QUICKSELECT_TARGET
                    | tyrus_core::algorithm::BINARY_SEARCH_TARGET
                    | tyrus_core::algorithm::INTERPOLATION_SEARCH_TARGET
                    | tyrus_core::algorithm::EXPONENTIAL_SEARCH_TARGET => {
                        let result = self.emit_algorithm_runtime_call(callee, args, None, None)?;
                        return Ok(result);
                    }
                    tyrus_core::algorithm::KMP_SEARCH_TARGET
                    | tyrus_core::algorithm::Z_ALGORITHM_TARGET
                    | tyrus_core::algorithm::RABIN_KARP_TARGET
                    | tyrus_core::algorithm::BOYER_MOORE_TARGET
                    | tyrus_core::algorithm::AHO_CORASICK_TARGET
                    | tyrus_core::algorithm::LEVENSHTEIN_TARGET => {
                        return self.emit_string_search_call(callee, args);
                    }
                    tyrus_core::algorithm::KMP_SEARCH_INFO_TARGET => {
                        return self.emit_kmp_search_info_call(args);
                    }
                    tyrus_core::algorithm::Z_ALGORITHM_INFO_TARGET => {
                        return self.emit_z_algorithm_info_call(args);
                    }
                    tyrus_core::algorithm::RABIN_KARP_INFO_TARGET => {
                        return self.emit_rabin_karp_info_call(args);
                    }
                    tyrus_core::algorithm::BOYER_MOORE_INFO_TARGET => {
                        return self.emit_boyer_moore_info_call(args);
                    }
                    tyrus_core::algorithm::AHO_CORASICK_INFO_TARGET => {
                        return self.emit_aho_corasick_info_call(args);
                    }
                    tyrus_core::algorithm::LEVENSHTEIN_INFO_TARGET => {
                        return self.emit_levenshtein_info_call(args);
                    }
                    _ => {}
                }
                if let Some(result) = self.emit_cli_prompt(callee, args) {
                    return result;
                }
                let is_user_defined = self.fn_signatures.contains_key(callee)
                    || self.generic_fns.contains_key(callee)
                    || self.load_var(callee).is_some();
                if !is_user_defined && type_args.is_empty() {
                    if let Some(result) = self.emit_conversion_builtin(callee, args)? {
                        return Ok(result);
                    }
                    if let Some(result) = self.emit_float_predicate_builtin(callee, args)? {
                        return Ok(result);
                    }
                    if let Some(result) = self.emit_assert_builtin(callee, args, expr.span)? {
                        return Ok(result);
                    }
                    if let Some(result) = self.emit_print_builtin(callee, args)? {
                        return Ok(result);
                    }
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
                let param_meta_clone = self.fn_param_metadata.get(callee).cloned().or_else(|| {
                    self.generic_fns
                        .get(callee)
                        .map(|definition| definition.params.clone())
                });
                let has_param_meta = param_meta_clone.is_some();
                let has_rest = param_meta_clone
                    .as_ref()
                    .and_then(|m| m.last())
                    .is_some_and(|p| p.rest);
                let mut compiled_args =
                    Vec::with_capacity(expected_params.as_ref().map_or(args.len(), |p| p.len()));
                let mut compiled_arg_values =
                    Vec::with_capacity(expected_params.as_ref().map_or(args.len(), |p| p.len()));
                let mut async_argument_cleanups = Vec::new();
                // `T?` argument boxes the pending-result bookkeeping would not
                // track (inside an async frame, or under optional chaining):
                // released right after the call instead of never.
                let mut borrowed_optional_boxes = Vec::new();
                // Closure values created just to be passed, an inline arrow or a
                // call result, own a reference no binding will release. The
                // callee borrows them, or retains its own reference if it keeps
                // one, so releasing after the call frees them without touching a
                // reference the callee kept.
                let mut closure_arg_temporaries: Vec<BasicValueEnum<'ctx>> = Vec::new();
                let async_callee = self.async_functions.contains(callee);
                if let Some(expected) = &expected_params {
                    let fixed_count = if has_rest {
                        expected.len().saturating_sub(1)
                    } else {
                        expected.len()
                    };
                    for (index, param_type) in expected.iter().take(fixed_count).enumerate() {
                        let value = if let Some(arg) = args.get(index) {
                            self.emit_expr_as(arg, param_type)?
                        } else if has_param_meta {
                            if let Some(meta) = param_meta_clone.as_ref() {
                                if let Some(param) = meta.get(index) {
                                    if let Some(default) = &param.default_value {
                                        self.emit_expr_as(default, param_type)?
                                    } else if param.optional || param.rest {
                                        // Optional param without default: pass null
                                        let ptr_ty =
                                            self.context.ptr_type(inkwell::AddressSpace::default());
                                        ptr_ty.const_null().into()
                                    } else {
                                        let pattern_display = match &param.pattern {
                                            ParamPattern::Name(n) => n.clone(),
                                            ParamPattern::Array(names) => {
                                                format!("[{}]", names.join(", "))
                                            }
                                            ParamPattern::Object(names) => {
                                                format!("{{{}}}", names.join(", "))
                                            }
                                        };
                                        return Err(format!(
                                            "error: missing required argument for `{callee}` param `{pattern_display}`"
                                        ));
                                    }
                                } else {
                                    // No metadata for this param, unexpected
                                    self.emit_expr_as(
                                        &Expr::synthetic(ExprKind::Null),
                                        &Type::Optional(Box::new(param_type.clone())),
                                    )?
                                }
                            } else {
                                self.emit_expr_as(
                                    &Expr::synthetic(ExprKind::Null),
                                    &Type::Optional(Box::new(param_type.clone())),
                                )?
                            }
                        } else {
                            self.emit_expr_as(
                                &Expr::synthetic(ExprKind::Null),
                                &Type::Optional(Box::new(param_type.clone())),
                            )?
                        };
                        // Coercing a bare argument into `T?` allocates the
                        // optional box in the caller. The callee only borrows
                        // that box, so it remains a caller-owned temporary on
                        // both the normal path and the pre-call validation
                        // failure path. Register the box independently from
                        // any owned payload produced while evaluating the
                        // argument: `Value` releases only the container, while
                        // the payload keeps its own precise pending plan.
                        if let Some(argument) = args.get(index) {
                            let source_is_optional = self
                                .expr_type_hint(argument)
                                .map(|hint| self.resolve_type(&hint))
                                .is_some_and(|hint| {
                                    matches!(transparent_codegen_type(&hint), Type::Optional(_))
                                });
                            if matches!(transparent_codegen_type(param_type), Type::Optional(_))
                                && !source_is_optional
                                && !matches!(argument.kind(), ExprKind::Null | ExprKind::None)
                            {
                                let tracked = (self.async_results.is_empty()
                                    || self.async_temporaries_tracked > 0)
                                    && self.optional_chain_depth == 0;
                                if tracked {
                                    self.record_owned_native_result_with(
                                        value,
                                        param_type.clone(),
                                        crate::ReleasePlan::Value,
                                    );
                                } else if !async_callee {
                                    borrowed_optional_boxes.push((argument.clone(), value));
                                }
                            }
                        }
                        if async_callee {
                            if let Some(argument) = args.get(index) {
                                async_argument_cleanups.push((
                                    value,
                                    param_type.clone(),
                                    argument.clone(),
                                ));
                            } else if let Some(default) = param_meta_clone
                                .as_ref()
                                .and_then(|metadata| metadata.get(index))
                                .and_then(|parameter| parameter.default_value.as_ref())
                            {
                                async_argument_cleanups.push((
                                    value,
                                    param_type.clone(),
                                    default.as_ref().clone(),
                                ));
                            }
                        }
                        if let Some(argument) = args.get(index) {
                            if self.is_temporary_closure_argument(argument, param_type) {
                                closure_arg_temporaries.push(value);
                            }
                        }
                        compiled_args.push(value.into());
                        compiled_arg_values.push(value);
                    }
                    if has_rest {
                        // The rest parameter is one array argument; collect the
                        // trailing call arguments into an array literal and emit
                        // that, reusing array codegen (individual values,
                        // `...spread` elements, and the empty case all work).
                        let rest_type = &expected[fixed_count];
                        let rest_elements: Vec<Expr> =
                            args.iter().skip(fixed_count).cloned().collect();
                        let rest_array = Expr::synthetic(ExprKind::ArrayLit(rest_elements));
                        let value = self.emit_expr_as(&rest_array, rest_type)?;
                        if async_callee {
                            async_argument_cleanups.push((
                                value,
                                rest_type.clone(),
                                rest_array.clone(),
                            ));
                        }
                        compiled_args.push(value.into());
                        compiled_arg_values.push(value);
                    }
                } else {
                    for arg in args.iter() {
                        let value = self.emit_expr(arg)?;
                        compiled_args.push(value.into());
                        compiled_arg_values.push(value);
                    }
                }

                // A decorated parameter can reject before the callee returns.
                // Validate direct-call arguments while their temporary
                // ownership still belongs to this caller, so the failure path
                // can release them before longjmp abandons the call site. The
                // callee retains its entry validation for indirect calls,
                // which do not carry declaration metadata at their call site.
                let validates_arguments = param_meta_clone.as_ref().is_some_and(|parameters| {
                    parameters
                        .iter()
                        .any(|parameter| !parameter.decorators.is_empty())
                });
                if validates_arguments {
                    self.emit_validation_issues_begin();
                    if let (Some(parameters), Some(parameter_types)) =
                        (param_meta_clone.as_ref(), expected_params.as_ref())
                    {
                        for ((parameter, parameter_type), value) in parameters
                            .iter()
                            .zip(parameter_types)
                            .zip(compiled_arg_values.iter().copied())
                        {
                            let ParamPattern::Name(target) = &parameter.pattern else {
                                continue;
                            };
                            let validator_type = super::validators::validator_parameter_type(
                                parameter,
                                parameter_type,
                            );
                            self.emit_parameter_validator_call(
                                callee,
                                target,
                                value,
                                &validator_type,
                                &parameter.decorators,
                            )?;
                        }
                    }
                    self.emit_validation_issues_finish();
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
                    // What a function value throws was checked; the call only
                    // needs its shape.
                    let ty = match ty {
                        Type::Throws { function, .. } => *function,
                        other => other,
                    };
                    let Type::Function {
                        ref params,
                        ref ret,
                    } = ty
                    else {
                        return Err(format!("error: `{callee}` is not callable"));
                    };
                    let is_varargs = params.last().is_some_and(|_| {
                        self.fn_param_metadata
                            .get(callee)
                            .and_then(|m| m.last())
                            .is_some_and(|p| p.rest)
                    });
                    if !is_varargs && compiled_args.len() != params.len() {
                        return Err(format!(
                            "error: `{callee}` expects {} argument(s), found {}",
                            params.len(),
                            compiled_args.len()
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

                for (argument, value) in borrowed_optional_boxes {
                    self.release_borrowed_optional_argument(&argument, value);
                }
                for (value, ty, expression) in async_argument_cleanups {
                    self.emit_async_cleanup_source_expression(value, &ty, &expression)?;
                }
                for closure in closure_arg_temporaries {
                    self.emit_closure_release(closure)?;
                }

                let result = call
                    .try_as_basic_value()
                    .basic()
                    .unwrap_or_else(|| self.context.i32_type().const_int(0, false).into());
                if is_user_defined && !async_callee {
                    // A `Map` and a `Set` are claimed only from a callee that
                    // provably allocated what it returns.
                    //
                    // A string return can be claimed unconditionally because it
                    // is copied on the way out, so the caller always holds an
                    // allocation of its own. A `Map` is a shared handle and is
                    // not copied: claiming every one of them made
                    // `(m) => m` free a map its caller still owned, 1400
                    // invalid frees in a fifty-iteration loop.
                    let owned_container = self.fn_owned_returns.contains(callee.as_str());
                    let conditionally_owned_container = !owned_container
                        && self
                            .fn_conditionally_owned_returns
                            .contains(callee.as_str());
                    // `expr_type_hint` does not resolve a generic call's
                    // concrete return type (it never annotates that AST
                    // shape), so a call like `identity(...)` silently never
                    // reached this registration at all, falling back to the
                    // same read-only substitution `owned_user_function_call`
                    // uses closes that gap for the callee's own result, the
                    // other half of what left a generic call's return value
                    // unclaimed.
                    if let Some(ty) = self
                        .expr_type_hint(expr)
                        .or_else(|| self.generic_call_return_type(callee, type_args, args))
                        .map(|ty| self.resolve_type(&ty))
                        .filter(|ty| {
                            self.async_owned_value_supported(ty)
                                // Every native collection handle, not just the
                                // five this once listed: the rest leaked the
                                // moment a function returned one, since nothing
                                // here claimed what the callee had allocated.
                                || ((owned_container || conditionally_owned_container)
                                    && native_collection_handle(transparent_codegen_type(ty)))
                        })
                    {
                        if conditionally_owned_container {
                            // The callee just wrote whether *this* call
                            // allocated into `tyrus.return.owned`; loading it
                            // here, immediately after the call, is a
                            // straight-line read that dominates every later
                            // use of it, the same discipline the throw/catch
                            // ownership bit already relies on.
                            let global = self.get_or_declare_return_owned();
                            let bit = self
                                .builder
                                .build_load(
                                    self.context.bool_type(),
                                    global.as_pointer_value(),
                                    "return.owned",
                                )
                                .unwrap()
                                .into_int_value();
                            self.record_conditionally_owned_result(result, ty, bit);
                        } else {
                            self.record_owned_native_result(result, ty);
                        }
                    }
                }
                Ok(result)
            }

            Expr {
                kind:
                    ExprKind::MethodCall {
                        object,
                        method,
                        type_args,
                        args,
                        ..
                    },
                ..
            } => {
                // Enum variant constructor: `EnumName.Variant(args)`
                if let ExprKind::Ident(type_name) = object.as_ref().kind() {
                    if let Some(enum_info) = self.enums.get(type_name).cloned() {
                        if let Some((_, _)) = enum_info.members.iter().find(|(m, _)| m == method) {
                            let variant_index = enum_info
                                .members
                                .iter()
                                .position(|(m, _)| m == method)
                                .unwrap();
                            return self.emit_enum_variant_constructor(
                                type_name,
                                method,
                                variant_index,
                                &enum_info,
                                args,
                            );
                        }
                    }
                }
                // `expect(actual).toBe(...)` and its `.not` chains: handled by
                // the test module. Returns `None` when the receiver is not an
                // expectation, so the normal method paths below still run.
                if let Some(result) = self.emit_test_method_call(object, method, args)? {
                    return Ok(result);
                }
                if let Some(result) = self.emit_array_static_method(object, method, args) {
                    return result;
                }
                if let Some(result) =
                    self.emit_promise_static_method(object, method, type_args, args)
                {
                    return result;
                }
                if let Some(result) = self.emit_algorithm_static_method(object, method, args) {
                    return result;
                }
                self.emit_method_call(object, method, type_args, args)
            }
            Expr {
                kind:
                    ExprKind::OptionalMethodCall {
                        object,
                        method,
                        args,
                        ..
                    },
                ..
            } => self.emit_optional_method_call(object, method, args),
            Expr {
                kind: ExprKind::OptionalFieldAccess { object, field },
                ..
            } => self.emit_optional_field_access(object, field),

            Expr {
                kind: ExprKind::PrefixIncr(inner),
                ..
            } => self.emit_incr_decr(inner, false, false),
            Expr {
                kind: ExprKind::PrefixDecr(inner),
                ..
            } => self.emit_incr_decr(inner, true, false),
            Expr {
                kind: ExprKind::PostfixIncr(inner),
                ..
            } => self.emit_incr_decr(inner, false, true),
            Expr {
                kind: ExprKind::PostfixDecr(inner),
                ..
            } => self.emit_incr_decr(inner, true, true),

            Expr {
                kind:
                    ExprKind::Ternary {
                        cond,
                        then_expr,
                        else_expr,
                    },
                ..
            } => self.emit_ternary(cond, then_expr, else_expr),

            Expr {
                kind:
                    ExprKind::If {
                        cond,
                        then_block,
                        else_block,
                    },
                ..
            } => self.emit_if_expr(cond, then_block, else_block.as_deref()),

            Expr {
                kind: ExprKind::Loop { body },
                ..
            } => self.emit_loop_expr(expr, body),

            Expr {
                kind:
                    ExprKind::ArrowFn {
                        is_async,
                        params,
                        ret_type,
                        body,
                        ..
                    },
                ..
            } => {
                if *is_async {
                    self.emit_async_arrow_fn(params, ret_type, body)
                } else {
                    // Taken, not read: the flag belongs to the one declaration
                    // that set it, and a closure nested inside this one would
                    // otherwise inherit an answer computed for its parent.
                    let confined = std::mem::take(&mut self.confined_closure_pending);
                    self.emit_arrow_fn(params, ret_type, body, !confined)
                }
            }
            Expr {
                kind: ExprKind::TypeAssert { value, ty },
                ..
            } => {
                let source = self.expr_type_hint(value);
                let resolved = self.resolve_type(ty);
                // A literal must be allocated with the asserted element layout.
                // Coercing the array header after emission cannot resize its buffer.
                if matches!(
                    value.kind(),
                    ExprKind::ArrayLit(_) | ExprKind::ArrayRepeat { .. }
                ) && matches!(transparent_codegen_type(&resolved), Type::Array(_))
                {
                    return self.emit_expr_as(value, &resolved);
                }
                if matches!(transparent_codegen_type(&resolved), Type::F128) {
                    if let ExprKind::FloatLit(literal) = value.kind() {
                        return Ok(const_float_literal(self.context.f128_type(), literal).into());
                    }
                }
                if let Type::Optional(inner) = transparent_codegen_type(&resolved) {
                    let inner = inner.as_ref().clone();
                    if let Some(cast) =
                        self.emit_fallible_numeric_cast(value, source.as_ref(), &inner)
                    {
                        let cast = cast?;
                        // A fresh box this expression alone is responsible
                        // for, nothing claimed it before, whether bound,
                        // discarded, or chained into another cast.
                        self.record_owned_native_result_with(
                            cast,
                            Type::Optional(Box::new(inner)),
                            crate::ReleasePlan::Value,
                        );
                        return Ok(cast);
                    }
                }
                let val = self.emit_expr(value)?;
                self.coerce_value_with_source(value, val, source.as_ref(), ty)
            }
            Expr {
                kind: ExprKind::ConstAssert(inner),
                ..
            } => {
                // `[...] as const` is a tuple, so it is built as one rather than
                // as the array literal it is written with.
                if let ExprKind::ArrayLit(values) = inner.kind() {
                    if let Type::Tuple(elements) = transparent_codegen_type(
                        &tyrus_core::type_checker::const_assertion_type(inner),
                    )
                    .clone()
                    {
                        return self.emit_tuple_literal(values, &elements);
                    }
                }
                self.emit_expr(inner)
            }
            Expr {
                kind: ExprKind::Spread(inner),
                ..
            } => self.emit_expr(inner),

            Expr {
                kind: ExprKind::In { key, object },
                ..
            } => self.emit_in(key, object),

            Expr {
                kind: ExprKind::Is { expr, ty },
                ..
            } => self.emit_is(expr, ty),

            Expr {
                kind:
                    ExprKind::Range {
                        start,
                        end,
                        inclusive,
                    },
                ..
            } => self.emit_range_literal(start, end, *inclusive),
        }
    }

    /// `key in object` / (via `ExprKind::Not`) `key not in object`. Dispatches
    /// on the resolved type of `object`, all but the last arm delegating to
    /// codegen already exercised by `.includes()`/`.has()`/`.contains()`:
    /// - `Range<T>` → the same bounds check `.contains()` uses.
    /// - `Array`/`Tuple` → `emit_array_method(.., "includes", ..)`.
    /// - `Map`/`Set` → `emit_map_method`/`emit_set_method(.., "has", ..)`.
    /// - anything else → the original structural "does this object have a
    ///   field named `key`" `strcmp` check.
    fn emit_in(&mut self, key: &Expr, object: &Expr) -> Result<BasicValueEnum<'ctx>, String> {
        let object_ty = self.expr_type_hint(object).map(|t| self.resolve_type(&t));
        match object_ty.as_ref().map(transparent_codegen_type) {
            Some(Type::Range(element)) => {
                let element = element.as_ref().clone();
                let range_value = self.emit_expr(object)?.into_struct_value();
                let needle = self.emit_expr_as(key, &element)?;
                self.emit_range_contains(range_value, needle, &element)
            }
            Some(Type::Array(_)) | Some(Type::Tuple(_)) => {
                self.emit_array_method(object, "includes", std::slice::from_ref(key))
            }
            Some(Type::Map(map_key, map_value)) => {
                let map_key = map_key.as_ref().clone();
                let map_value = map_value.as_ref().clone();
                self.emit_map_method(
                    object,
                    &map_key,
                    &map_value,
                    "has",
                    std::slice::from_ref(key),
                )
            }
            Some(Type::Set(element)) => {
                let element = element.as_ref().clone();
                self.emit_set_method(object, &element, "has", std::slice::from_ref(key))
            }
            Some(Type::UnionFind(element)) => {
                let element = element.as_ref().clone();
                self.emit_set_method(object, &element, "has", std::slice::from_ref(key))
            }
            _ => self.emit_in_object_field_check(key, object),
        }
    }

    /// `expr is Type`, runtime type tag check for union types.
    /// Returns `true` if the runtime variant matches the target type.
    fn emit_is(&mut self, expr: &Expr, ty: &Type) -> Result<BasicValueEnum<'ctx>, String> {
        if let ExprKind::Ident(name) = expr.kind() {
            if let Some(answer) = self.emit_error_subtype_is(name, ty)? {
                return Ok(answer);
            }
        }
        let expr_ty = self.expr_type_hint(expr);
        let resolved = expr_ty.as_ref().map(|t| self.resolve_type(t));
        let bool_ty = self.context.bool_type();

        match resolved.as_ref().map(transparent_codegen_type) {
            Some(Type::Union(variants)) => {
                // Find the index of the target type in the union variants
                let target_idx = variants.iter().position(|v| self.types_assignable(v, ty));
                match target_idx {
                    Some(idx) => {
                        // Load the union tag and compare. A union local arrives
                        // loaded, as the value itself rather than a pointer to it,
                        // so it is placed in a slot to read the tag from.
                        let emitted = self.emit_expr(expr)?;
                        let union_ptr = if emitted.is_pointer_value() {
                            emitted.into_pointer_value()
                        } else {
                            let slot = self
                                .builder
                                .build_alloca(emitted.get_type(), "is.union")
                                .map_err(|e| format!("is slot: {e}"))?;
                            self.builder
                                .build_store(slot, emitted)
                                .map_err(|e| format!("is store: {e}"))?;
                            slot
                        };
                        let tag = self.load_union_tag(variants, union_ptr)?;
                        let cmp = self
                            .builder
                            .build_int_compare(
                                IntPredicate::EQ,
                                tag,
                                self.context.i8_type().const_int(idx as u64, false),
                                "is.cmp",
                            )
                            .map_err(|e| format!("is cmp: {e}"))?;
                        Ok(cmp.into())
                    }
                    None => {
                        // Target type is not in the union, always false
                        Ok(bool_ty.const_int(0, false).into())
                    }
                }
            }
            Some(_) => {
                // Non-union type: check type compatibility at compile time
                let compatible = self.types_assignable(&resolved.unwrap(), ty);
                Ok(bool_ty.const_int(compatible as u64, false).into())
            }
            None => {
                // No type hint available: emit the expression and return true
                // (conservative fallback, the type checker should have caught errors)
                self.emit_expr(expr)?;
                Ok(bool_ty.const_int(1, false).into())
            }
        }
    }

    /// Whether `candidate` is assignable to `target` for the purpose of `is` checks.
    pub(super) fn types_assignable(&self, candidate: &Type, target: &Type) -> bool {
        match (
            transparent_codegen_type(candidate),
            transparent_codegen_type(target),
        ) {
            (Type::Union(variants), _) => variants.iter().any(|v| self.types_assignable(v, target)),
            (_, Type::Union(variants)) => {
                variants.iter().any(|v| self.types_assignable(candidate, v))
            }
            (a, b) => a == b,
        }
    }

    /// The original `in` semantics: "does `object`'s compile-time type have a
    /// field named `key`", resolved via `strcmp` against the field names
    /// known statically from `object`'s `Named`/`Object` type.
    fn emit_in_object_field_check(
        &mut self,
        key: &Expr,
        object: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let obj_ty = self.expr_type_hint(object).map(|t| self.resolve_type(&t));
        let field_names: Vec<String> = match &obj_ty {
            Some(Type::Named(n)) => self
                .interfaces
                .get(n.as_str())
                .map(|f| f.iter().map(|field| field.name.clone()).collect())
                .unwrap_or_default(),
            Some(Type::Object(fields)) => fields.iter().map(|f| f.name.clone()).collect(),
            _ => vec![],
        };

        let i1_ty = self.context.bool_type();
        let key_val = self.emit_expr(key)?.into_struct_value();
        // Result = OR of `key == fieldName` for each field.
        let mut result = i1_ty.const_zero();
        for field in &field_names {
            let field_ptr = self.const_string_abi(field, "in.field").into_struct_value();
            let is_eq = self.emit_string_equals(key_val, field_ptr, "in.eq")?;
            result = self.builder.build_or(result, is_eq, "in.acc").unwrap();
        }
        Ok(result.into())
    }

    /// Builds the `{ start, end, inclusive }` struct value for `start..end` /
    /// `start..=end`. Numeric-only and Copy, so this never registers an owned
    /// result.
    fn emit_range_literal(
        &mut self,
        start: &Expr,
        end: &Expr,
        inclusive: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let element = self
            .expr_type_hint(start)
            .or_else(|| self.expr_type_hint(end))
            .ok_or_else(|| "error: cannot infer the element type of a range".to_string())?;
        let start_val = self.emit_expr_as(start, &element)?;
        let end_val = self.emit_expr_as(end, &element)?;
        let struct_ty = self
            .llvm_type(&Type::Range(Box::new(element)))
            .into_struct_type();
        let value = struct_ty.get_undef();
        let value = self
            .builder
            .build_insert_value(value, start_val, 0, "range.start")
            .unwrap()
            .into_struct_value();
        let value = self
            .builder
            .build_insert_value(value, end_val, 1, "range.end")
            .unwrap()
            .into_struct_value();
        let inclusive_val = self.context.bool_type().const_int(inclusive as u64, false);
        let value = self
            .builder
            .build_insert_value(value, inclusive_val, 2, "range.inclusive")
            .unwrap()
            .into_struct_value();
        Ok(value.into())
    }

    /// `range.contains(needle)`, `needle >= start && (inclusive ? needle <=
    /// end : needle < end)`, matching numeric vs. integer signedness the same
    /// way `emit_comparison` does for `>`/`<`.
    pub(super) fn emit_range_contains(
        &mut self,
        range_value: inkwell::values::StructValue<'ctx>,
        needle: BasicValueEnum<'ctx>,
        element: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let start = self
            .builder
            .build_extract_value(range_value, 0, "range.start")
            .unwrap();
        let end = self
            .builder
            .build_extract_value(range_value, 1, "range.end")
            .unwrap();
        let inclusive = self
            .builder
            .build_extract_value(range_value, 2, "range.inclusive")
            .unwrap()
            .into_int_value();
        let unsigned = is_unsigned_int_type(transparent_codegen_type(element));
        let (ge_int, le_int, lt_int) = if unsigned {
            (IntPredicate::UGE, IntPredicate::ULE, IntPredicate::ULT)
        } else {
            (IntPredicate::SGE, IntPredicate::SLE, IntPredicate::SLT)
        };
        let ge = self
            .emit_comparison(
                needle,
                start,
                ge_int,
                inkwell::FloatPredicate::OGE,
                "range.ge",
            )?
            .into_int_value();
        let le = self
            .emit_comparison(
                needle,
                end,
                le_int,
                inkwell::FloatPredicate::OLE,
                "range.le",
            )?
            .into_int_value();
        let lt = self
            .emit_comparison(
                needle,
                end,
                lt_int,
                inkwell::FloatPredicate::OLT,
                "range.lt",
            )?
            .into_int_value();
        let end_ok = self
            .builder
            .build_select(inclusive, le, lt, "range.end_ok")
            .unwrap()
            .into_int_value();
        Ok(self
            .builder
            .build_and(ge, end_ok, "range.contains")
            .unwrap()
            .into())
    }

    fn emit_object_update(
        &mut self,
        base: &Expr,
        values: &[(String, Expr)],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let object_type = self
            .expr_type_hint(base)
            .ok_or_else(|| "error: cannot infer object type for object update".to_string())?;
        let Type::Named(name) = transparent_codegen_type(&object_type) else {
            return Err("error: object update requires an interface value".to_string());
        };
        let fields = self
            .interfaces
            .get(name)
            .cloned()
            .ok_or_else(|| format!("error: unknown interface `{name}`"))?;
        let mut result = self.emit_expr(base)?.into_struct_value();
        // Which *overridden* fields this update will have to release, and
        // how, never the base's own, un-overridden fields, which are
        // aliased through this result rather than owned by it, so walking
        // all of them here would double-free whatever the base itself
        // already owns. Symmetric to `emit_object_literal_fields`'s own
        // `field_plans`, just scoped to the indices this update actually
        // touches.
        let mut field_plans: Vec<(usize, crate::ReleasePlan)> = Vec::new();
        for (field_name, expression) in values {
            let index = fields
                .iter()
                .position(|candidate| candidate.name == *field_name)
                .ok_or_else(|| format!("error: interface `{name}` has no field `{field_name}`"))?;
            let storage_type = field_storage_type(&fields[index]);
            self.validation_target_path.push(field_name.clone());
            let emitted = self.emit_expr_as(expression, &storage_type);
            self.validation_target_path.pop();
            let value = emitted?;
            // A `T?` field coerced from a bare value here passes through
            // `emit_optional_box`, which never registers its own release,
            // see the identical gate in `emit_object_literal_fields` for the
            // full reasoning. Registering it here, then immediately taking
            // it back via `take_owned_native_result` below (exactly like
            // that function), keeps the claim self-contained: the pending
            // entry never survives past this field, so it can never also
            // be picked up a second time by the caller's own "does this
            // value have a nested pending result" fallback (`VarDecl`'s
            // `has_nested_owned_native_results`), which is what happened
            // when this used to register the box but leave it dangling for
            // that fallback to find: both it and this function's own
            // discard freed the same pointer.
            let boxed_here = matches!(transparent_codegen_type(&storage_type), Type::Optional(_))
                && !matches!(expression.kind(), ExprKind::Null | ExprKind::None)
                && !self
                    .expr_type_hint(expression)
                    .map(|hint| self.resolve_type(&hint))
                    .is_some_and(|hint| {
                        matches!(transparent_codegen_type(&hint), Type::Optional(_))
                    })
                && self.pending_owned_native_results.is_empty();
            if boxed_here {
                self.record_owned_native_result_with(
                    value,
                    storage_type.clone(),
                    crate::ReleasePlan::Value,
                );
            }
            if let Some(plan) = self.take_owned_native_result(value) {
                field_plans.push((index, plan));
            }
            result = self
                .builder
                .build_insert_value(result, value, index as u32, field_name)
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        let value: BasicValueEnum<'ctx> = result.into();
        if !field_plans.is_empty() {
            self.record_owned_native_result_with(
                value,
                object_type.clone(),
                crate::ReleasePlan::Fields(field_plans),
            );
        }
        self.emit_named_object_validator_call(name, value)?;
        Ok(value)
    }

    fn emit_numeric_constant(&self, type_name: &str, field: &str) -> Option<BasicValueEnum<'ctx>> {
        match (type_name, field) {
            ("i8", "MIN") => Some(
                self.context
                    .i8_type()
                    .const_int(i8::MIN as u64, true)
                    .into(),
            ),
            ("i8", "MAX") => Some(
                self.context
                    .i8_type()
                    .const_int(i8::MAX as u64, true)
                    .into(),
            ),
            ("i16", "MIN") => Some(
                self.context
                    .i16_type()
                    .const_int(i16::MIN as u64, true)
                    .into(),
            ),
            ("i16", "MAX") => Some(
                self.context
                    .i16_type()
                    .const_int(i16::MAX as u64, true)
                    .into(),
            ),
            ("u8", "MIN") => Some(self.context.i8_type().const_zero().into()),
            ("u8", "MAX") => Some(self.context.i8_type().const_all_ones().into()),
            ("u16", "MIN") => Some(self.context.i16_type().const_zero().into()),
            ("u16", "MAX") => Some(self.context.i16_type().const_all_ones().into()),
            ("i32", "MIN") => Some(
                self.context
                    .i32_type()
                    .const_int(i32::MIN as u64, true)
                    .into(),
            ),
            ("i32", "MAX") => Some(
                self.context
                    .i32_type()
                    .const_int(i32::MAX as u64, true)
                    .into(),
            ),
            ("i64", "MIN") => Some(
                self.context
                    .i64_type()
                    .const_int(i64::MIN as u64, true)
                    .into(),
            ),
            ("i64", "MAX") => Some(
                self.context
                    .i64_type()
                    .const_int(i64::MAX as u64, true)
                    .into(),
            ),
            ("i128", "MIN") => Some(
                self.context
                    .i128_type()
                    .const_int_arbitrary_precision(&[0, 0x8000_0000_0000_0000])
                    .into(),
            ),
            ("i128", "MAX") => Some(
                self.context
                    .i128_type()
                    .const_int_arbitrary_precision(&[u64::MAX, 0x7fff_ffff_ffff_ffff])
                    .into(),
            ),
            // `isize` and `usize` are as wide as a pointer on the target machine,
            // so they have no portable bounds and expose no `MIN`/`MAX`; the type
            // checker rejects the access before code generation sees it.
            ("u32", "MIN") => Some(self.context.i32_type().const_zero().into()),
            ("u32", "MAX") => Some(self.context.i32_type().const_all_ones().into()),
            ("u64", "MIN") => Some(self.context.i64_type().const_zero().into()),
            ("u64", "MAX") => Some(self.context.i64_type().const_all_ones().into()),
            ("u128", "MIN") => Some(self.context.i128_type().const_zero().into()),
            ("u128", "MAX") => Some(self.context.i128_type().const_all_ones().into()),
            ("f32", "MIN") => Some(self.context.f32_type().const_float(f32::MIN as f64).into()),
            ("f32", "MAX") => Some(self.context.f32_type().const_float(f32::MAX as f64).into()),
            ("f64", "MIN") => Some(self.context.f64_type().const_float(f64::MIN).into()),
            ("f64", "MAX") => Some(self.context.f64_type().const_float(f64::MAX).into()),
            ("f128", "MIN") => Some(
                unsafe {
                    self.context
                        .f128_type()
                        .const_float_from_string("-1.18973149535723176508575932662800702e4932")
                }
                .into(),
            ),
            ("f128", "MAX") => Some(
                unsafe {
                    self.context
                        .f128_type()
                        .const_float_from_string("1.18973149535723176508575932662800702e4932")
                }
                .into(),
            ),
            ("decimal", "MIN") | ("decimal", "MAX") => {
                let coefficient = if field == "MIN" {
                    -Decimal::MAX_COEFFICIENT
                } else {
                    Decimal::MAX_COEFFICIENT
                };
                Some(
                    self.llvm_type(&Type::Decimal)
                        .into_struct_type()
                        .const_named_struct(&[
                            self.const_i128_value(coefficient).into(),
                            self.context
                                .i32_type()
                                .const_int((Decimal::MAX_ADJUSTED_EXPONENT - 33) as u64, true)
                                .into(),
                        ])
                        .into(),
                )
            }
            _ => None,
        }
    }

    /// Emit code to create an algebraic enum variant value (tagged union).
    fn emit_enum_variant(
        &mut self,
        type_name: &str,
        variant_name: &str,
        enum_info: &tyrus_core::ast::ResolvedEnum,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Find the variant index.
        let variant_index = enum_info
            .members
            .iter()
            .position(|(name, _)| name == variant_name)
            .ok_or_else(|| format!("enum variant `{}` not found", variant_name))?;

        // Get the LLVM type for this enum.
        let enum_ty = self.llvm_type(&Type::Named(type_name.to_string()));
        let struct_ty = enum_ty.into_struct_type();

        // Create the tag value.
        let tag_ty = self.context.i8_type();
        let tag_value = tag_ty.const_int(variant_index as u64, false);

        // Create the payload (zero-initialized for unit variants).
        let payload_ty = struct_ty
            .get_field_type_at_index(1)
            .unwrap()
            .into_array_type();
        let payload_value = payload_ty.const_zero();

        Ok(struct_ty
            .const_named_struct(&[tag_value.into(), payload_value.into()])
            .into())
    }

    /// Emit code to construct an algebraic enum variant with payload data.
    fn emit_enum_variant_constructor(
        &mut self,
        type_name: &str,
        _variant_name: &str,
        variant_index: usize,
        enum_info: &tyrus_core::ast::ResolvedEnum,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Get the LLVM type for this enum.
        let enum_ty = self.llvm_type(&Type::Named(type_name.to_string()));
        let struct_ty = enum_ty.into_struct_type();

        // Create the tag value.
        let tag_ty = self.context.i8_type();
        let tag_value = tag_ty.const_int(variant_index as u64, false);

        // Create and fill the payload.
        let payload_ty = struct_ty
            .get_field_type_at_index(1)
            .unwrap()
            .into_array_type();
        let byte_ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());

        // Allocate payload space on stack.
        let alloca = self
            .builder
            .build_alloca(payload_ty, "enum.payload")
            .unwrap();
        let byte_ptr = self
            .builder
            .build_pointer_cast(alloca, byte_ptr_ty, "enum.payload.byteptr")
            .map_err(|e| format!("pointer cast failed: {e}"))?;

        // Emit each argument and store it into the payload.
        match &enum_info.member_kinds[variant_index] {
            EnumPayload::Tuple(types) => {
                let mut offset: u64 = 0;
                for (arg, ty) in args.iter().zip(types) {
                    let value = self.emit_expr_as(arg, ty)?;
                    let llvm_ty = self.llvm_type(ty);
                    let size = self.type_layout(ty).0 as u64;
                    let arg_alloca = self.builder.build_alloca(llvm_ty, "enum.arg").unwrap();
                    self.builder.build_store(arg_alloca, value).unwrap();
                    let arg_byte_ptr = self
                        .builder
                        .build_pointer_cast(arg_alloca, byte_ptr_ty, "enum.arg.byteptr")
                        .map_err(|e| format!("pointer cast failed: {e}"))?;
                    let dest_ptr = unsafe {
                        self.builder
                            .build_gep(
                                self.context.i8_type(),
                                byte_ptr,
                                &[self.context.i64_type().const_int(offset, false)],
                                "enum.payload.offset",
                            )
                            .unwrap()
                    };
                    let size_val = self.context.i64_type().const_int(size, false);
                    self.builder
                        .build_memcpy(dest_ptr, 1, arg_byte_ptr, 1, size_val)
                        .map_err(|e| format!("memcpy failed: {e}"))?;
                    offset += size;
                }
            }
            EnumPayload::Struct(fields) => {
                if let Some(arg) = args.first() {
                    let arg_value = self.emit_expr_as(arg, &Type::Object(fields.clone()))?;
                    if let BasicValueEnum::StructValue(struct_val) = arg_value {
                        let mut offset: u64 = 0;
                        for (i, field) in fields.iter().enumerate() {
                            let field_val = self
                                .builder
                                .build_extract_value(
                                    struct_val,
                                    i as u32,
                                    &format!("enum.field.{}", field.name),
                                )
                                .map_err(|e| format!("extract_value failed: {e}"))?;
                            let llvm_ty = self.llvm_type(&field.ty);
                            let size = self.type_layout(&field.ty).0 as u64;
                            let field_alloca = self
                                .builder
                                .build_alloca(llvm_ty, "enum.field.alloca")
                                .unwrap();
                            self.builder.build_store(field_alloca, field_val).unwrap();
                            let field_byte_ptr = self
                                .builder
                                .build_pointer_cast(field_alloca, byte_ptr_ty, "enum.field.byteptr")
                                .map_err(|e| format!("pointer cast failed: {e}"))?;
                            let dest_ptr = unsafe {
                                self.builder
                                    .build_gep(
                                        self.context.i8_type(),
                                        byte_ptr,
                                        &[self.context.i64_type().const_int(offset, false)],
                                        "enum.payload.offset",
                                    )
                                    .unwrap()
                            };
                            let size_val = self.context.i64_type().const_int(size, false);
                            self.builder
                                .build_memcpy(dest_ptr, 1, field_byte_ptr, 1, size_val)
                                .map_err(|e| format!("memcpy failed: {e}"))?;
                            offset += size;
                        }
                    }
                }
            }
            EnumPayload::Unit => {}
        }

        // Load the completed payload.
        let payload_value = self
            .builder
            .build_load(payload_ty, alloca, "enum.payload.loaded")
            .unwrap();

        // The payload was assembled at runtime, so this cannot use
        // `const_named_struct`: LLVM constants cannot contain a load result.
        let with_tag = self
            .builder
            .build_insert_value(struct_ty.get_undef(), tag_value, 0, "enum.tag")
            .map_err(|e| format!("insert enum tag failed: {e}"))?;
        let enum_value = self
            .builder
            .build_insert_value(with_tag, payload_value, 1, "enum.value")
            .map_err(|e| format!("insert enum payload failed: {e}"))?;

        Ok(enum_value.into_struct_value().into())
    }

    pub(super) fn emit_expr_as(
        &mut self,
        expr: &Expr,
        expected: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let resolved_expected = self.resolve_type(expected);
        if &resolved_expected != expected {
            return self.emit_expr_as(expr, &resolved_expected);
        }
        // `Set()`/`Map()` written without type arguments take them from the
        // annotation, which is the only place they exist. The type checker has
        // already accepted the pairing; without this the constructor would
        // reach `emit_expr` with nothing to build from.
        match (transparent_codegen_type(expected), expr.kind()) {
            (Type::Set(element), ExprKind::NewSet { ty: None, initial }) => {
                let element = element.as_ref().clone();
                let set = self.emit_new_set(&element, initial.as_deref())?;
                self.record_owned_native_result(set, Type::Set(Box::new(element)));
                return Ok(set);
            }
            (
                Type::Map(key, value),
                ExprKind::NewMap {
                    key: None,
                    value: None,
                    initial,
                },
            ) => {
                let (key, value) = (key.as_ref().clone(), value.as_ref().clone());
                let map = self.emit_new_map(&key, &value, initial.as_deref())?;
                self.record_owned_native_result(map, Type::Map(Box::new(key), Box::new(value)));
                return Ok(map);
            }
            (
                Type::Array(element),
                ExprKind::MethodCall {
                    object,
                    method,
                    args,
                    ..
                },
            ) if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "Array")
                && method == "withCapacity" =>
            {
                let element = element.as_ref().clone();
                return self.emit_array_with_capacity(args, &element);
            }
            _ => {}
        }
        // A tuple filling an array is copied into storage the array owns: the
        // tuple lives in a stack slot, and an array outlives the scope it was
        // built in. Borrowing the slot here would leave a dangling buffer.
        if let Type::Array(element) = transparent_codegen_type(expected) {
            let element = element.as_ref().clone();
            if matches!(
                self.expr_type_hint(expr)
                    .as_ref()
                    .map(transparent_codegen_type),
                Some(Type::Tuple(_))
            ) {
                return self.materialize_tuple_as_array(expr, &element);
            }
        }
        // A `char` written as a one-character string literal lowers to its code
        // point. The type checker has already rejected any other length.
        if matches!(transparent_codegen_type(expected), Type::Char) {
            if let ExprKind::StrLit(text) = expr.kind() {
                if let Some(character) = text.chars().next() {
                    return Ok(self
                        .context
                        .i32_type()
                        .const_int(u64::from(character as u32), false)
                        .into());
                }
            }
        }
        if let Type::Result { success, error } = transparent_codegen_type(expected) {
            let variants = vec![success.as_ref().clone(), error.as_ref().clone()];
            if let ExprKind::FnCall { callee, args, .. } = expr.kind() {
                if callee == "Ok" && args.is_empty() && matches!(success.as_ref(), Type::Void) {
                    let union_ty = self.union_llvm_type(&variants);
                    let value = union_ty.const_zero();
                    return self
                        .builder
                        .build_insert_value(
                            value,
                            self.context.i8_type().const_zero(),
                            0,
                            "result.explicit.void",
                        )
                        .map(|value| value.into_struct_value().into())
                        .map_err(|error| error.to_string());
                }
                if matches!(callee.as_str(), "Ok" | "Err") && args.len() == 1 {
                    let variant = if callee == "Ok" { 0 } else { 1 };
                    let payload_ty = &variants[variant];
                    let payload = self.emit_expr_as(&args[0], payload_ty)?;
                    let union_ty = self.union_llvm_type(&variants);
                    let slot = self
                        .builder
                        .build_alloca(union_ty, "result.explicit")
                        .unwrap();
                    self.store_union_variant(&variants, slot, variant as u8, payload)?;
                    return self
                        .builder
                        .build_load(union_ty, slot, "result.explicit.value")
                        .map_err(|error| error.to_string());
                }
            }
            if self
                .expr_type_hint(expr)
                .map(|ty| matches!(self.resolve_type(&ty), Type::Result { .. }))
                .unwrap_or(false)
            {
                return self.emit_expr(expr);
            }
            return self
                .build_union_value(&variants, expr, "result.value")
                .map(|(value, _)| value);
        }
        if let Type::Union(variants) = transparent_codegen_type(expected) {
            // A value that is already a union keeps its payload but not its tag:
            // tags are positions in the variant list, so a different list needs
            // the value re-tagged rather than copied.
            if let Some(Type::Union(source)) = self
                .expr_type_hint(expr)
                .map(|ty| transparent_codegen_type(&self.resolve_type(&ty)).clone())
            {
                let value = self.emit_expr(expr)?;
                return self.emit_union_retag(value, &source, variants);
            }
            if let ExprKind::Ident(name) = expr.kind() {
                if let Some((ptr, ty)) = self.load_var(name) {
                    if let Type::Union(source) = transparent_codegen_type(&ty) {
                        let llvm_ty = self.llvm_type(&ty);
                        let value = self
                            .builder
                            .build_load(llvm_ty, ptr, name)
                            .map_err(|error| error.to_string())?;
                        return self.emit_union_retag(value, source, variants);
                    }
                }
            }
            return self
                .build_union_value(variants, expr, "union.value")
                .map(|(value, _)| value);
        }
        match (expr, expected) {
            (
                Expr {
                    kind: ExprKind::ConstAssert(inner),
                    ..
                },
                expected,
            ) => self.emit_expr_as(inner, expected),
            // `parseInt`/`parseFloat`/`Number` parse at the annotated width, so
            // `const port: i32? = parseInt(s)` calls the `i32` entry point and
            // yields absence when the text does not fit, instead of truncating.
            (
                Expr {
                    kind: ExprKind::FnCall { callee, args, .. },
                    ..
                },
                Type::Optional(target),
            ) if args.len() == 1 && parse_runtime_fn(callee, target).is_some() => {
                let function = parse_runtime_fn(callee, target).unwrap();
                let ptr = self.context.ptr_type(inkwell::AddressSpace::default());
                let text = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                let parse_fn =
                    self.declare_libc_fn(function, &[self.string_abi_type()], Some(ptr.into()));
                // The runtime returns a boxed value of the target width, or
                // null, a fresh allocation nothing here ever claimed, so
                // every `parseInt`/`parseFloat`/`Number` call leaked its box.
                let result = self
                    .builder
                    .build_call(parse_fn, &[text.into()], callee)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.record_owned_native_result_with(
                    result,
                    Type::Optional(target.clone()),
                    crate::ReleasePlan::Value,
                );
                Ok(result)
            }
            (
                Expr {
                    kind:
                        ExprKind::ArrowFn {
                            is_async,
                            params,
                            ret_type,
                            body,
                            ..
                        },
                    ..
                },
                Type::Function {
                    params: expected_params,
                    ret: expected_return,
                },
            ) => {
                // Taken, not read, for the same reason as the untyped arm: the
                // flag belongs to the declaration that set it, and a closure
                // nested inside this one must not inherit its answer.
                let confined = std::mem::take(&mut self.confined_closure_pending);
                self.emit_contextual_arrow_fn(
                    params,
                    ret_type,
                    body,
                    expected_params,
                    expected_return,
                    *is_async,
                    !confined,
                )
            }
            (
                Expr {
                    kind:
                        ExprKind::MethodCall {
                            object,
                            method,
                            args,
                            ..
                        },
                    ..
                },
                expected,
            ) if is_functional_array_method(method)
                // Every other name here is array-only, but `count` also
                // exists on `string` (a different codegen path entirely),
                // without this, `const len: usize = text.count();` forced
                // the array-only handling below onto a `string` receiver
                // and failed with "functional method requires an array".
                && matches!(
                    self.expr_type_hint(object)
                        .as_ref()
                        .map(transparent_codegen_type),
                    Some(Type::Array(_) | Type::Tuple(_))
                ) =>
            {
                let result =
                    self.emit_functional_array_method(object, method, args, Some(expected))?;
                // A call with an expected type comes through here instead of
                // `emit_method_call`, so the ownership recorded there never ran
                // for it: `const doubled: i32[] = xs.map(...)` leaked its buffer
                // while the same call used as a temporary did not. `find`/
                // `findLast` share this gap for their boxed `T?` result,
                // same reasoning as `emit_method_call`'s own registration:
                // the array is untouched, so a `string` inside the box still
                // aliases the array's own copy and only the box may be freed.
                if tyrus_core::async_types::array_method_allocates(method) {
                    let ty = self.resolve_type(expected);
                    match transparent_codegen_type(&ty) {
                        Type::Array(_) | Type::Tuple(_) => {
                            self.record_owned_native_result(result, ty);
                        }
                        Type::Optional(_)
                            if matches!(method.as_str(), "find" | "findLast" | "avg" | "avgBy") =>
                        {
                            self.record_owned_native_result_with(
                                result,
                                ty,
                                crate::ReleasePlan::Value,
                            );
                        }
                        _ => {}
                    }
                }
                Ok(result)
            }
            (
                Expr {
                    kind: ExprKind::ObjectLit(values),
                    ..
                },
                Type::Named(name),
            ) => self.emit_object_literal(name, values),
            (
                Expr {
                    kind: ExprKind::ObjectLit(values),
                    ..
                },
                Type::Object(fields),
            ) => self.emit_object_literal_with_fields(expected, fields, values),
            (
                Expr {
                    kind: ExprKind::ObjectLit(values),
                    ..
                },
                Type::Map(_, value_ty),
            ) => self.emit_map_literal(values, value_ty),
            (
                Expr {
                    kind: ExprKind::ObjectUpdate { .. },
                    ..
                },
                Type::Named(_),
            ) => self.emit_expr(expr),
            (
                Expr {
                    kind: ExprKind::ArrayLit(values),
                    ..
                },
                Type::Array(element),
            ) => self.emit_array_literal(values, element),
            (
                Expr {
                    kind: ExprKind::ArrayRepeat { value, count },
                    ..
                },
                Type::Array(element),
            ) => self.emit_array_repeat_literal(value, count, element),
            (
                Expr {
                    kind: ExprKind::ArrayLit(values),
                    ..
                },
                Type::Tuple(elements),
            ) => self.emit_tuple_literal(values, elements),
            (
                Expr {
                    kind: ExprKind::ArrayLit(values),
                    ..
                },
                Type::Readonly(inner),
            ) => match inner.as_ref() {
                Type::Array(element) => self.emit_array_literal(values, element),
                Type::Tuple(elements) => self.emit_tuple_literal(values, elements),
                _ => self.emit_expr_as(expr, inner),
            },
            (
                Expr {
                    kind: ExprKind::ArrayRepeat { value, count },
                    ..
                },
                Type::Readonly(inner),
            ) => match inner.as_ref() {
                Type::Array(element) => self.emit_array_repeat_literal(value, count, element),
                _ => self.emit_expr_as(expr, inner),
            },
            // Propagate the expected numeric type into a negated literal so a
            // value like `-9000000000` is emitted at the target width (i64) and
            // not truncated to the default i32.
            (
                Expr {
                    kind: ExprKind::Neg(inner),
                    ..
                },
                expected,
            ) if is_integer_type(expected) || is_float_type(expected) => {
                // Narrow the signed value, not its positive magnitude: 128
                // does not fit in i8, but the literal -128 does. Leave floating
                // negation on its own path so negative zero keeps its sign.
                if is_integer_type(expected) {
                    if let ExprKind::IntLit(magnitude) = inner.kind() {
                        if let Some(value) = magnitude.checked_neg() {
                            return self.emit_expr_as(
                                &Expr::new(ExprKind::IntLit(value), expr.span),
                                expected,
                            );
                        }
                    }
                }
                let value = self.emit_expr_as(inner, expected)?;
                if value.is_int_value() {
                    Ok(self
                        .builder
                        .build_int_neg(value.into_int_value(), "neg")
                        .unwrap()
                        .into())
                } else {
                    Ok(self
                        .builder
                        .build_float_neg(value.into_float_value(), "neg")
                        .unwrap()
                        .into())
                }
            }
            (
                Expr {
                    kind: ExprKind::IntLit(value),
                    ..
                },
                Type::I32,
            ) => Ok(self
                .context
                .i32_type()
                .const_int(*value as u64, true)
                .into()),
            (
                Expr {
                    kind: ExprKind::IntLit(value),
                    ..
                },
                Type::I64,
            ) => Ok(self
                .context
                .i64_type()
                .const_int(*value as u64, true)
                .into()),
            (
                Expr {
                    kind: ExprKind::IntLit(value),
                    ..
                },
                Type::I128,
            ) => Ok(self.const_i128_value(*value).into()),
            (
                Expr {
                    kind: ExprKind::IntLit(value),
                    ..
                },
                Type::Isize,
            ) => Ok(self.usize_type().const_int(*value as u64, true).into()),
            (
                Expr {
                    kind: ExprKind::IntLit(value),
                    ..
                },
                Type::U32,
            ) => Ok(self
                .context
                .i32_type()
                .const_int(*value as u64, false)
                .into()),
            (
                Expr {
                    kind: ExprKind::IntLit(value),
                    ..
                },
                Type::U64,
            ) => Ok(self
                .context
                .i64_type()
                .const_int(*value as u64, false)
                .into()),
            (
                Expr {
                    kind: ExprKind::IntLit(value),
                    ..
                },
                Type::U128,
            ) => Ok(self.const_i128_value(*value).into()),
            (
                Expr {
                    kind: ExprKind::IntLit(value),
                    ..
                },
                Type::Usize,
            ) => Ok(self.usize_type().const_int(*value as u64, false).into()),
            (
                Expr {
                    kind: ExprKind::UIntLit(value),
                    ..
                },
                Type::U128,
            ) => Ok(self.const_u128_value(*value).into()),
            (
                Expr {
                    kind: ExprKind::UIntLit(value),
                    ..
                },
                Type::Usize,
            ) => Ok(self.usize_type().const_int(*value as u64, false).into()),
            (
                Expr {
                    kind: ExprKind::FloatLit(value),
                    ..
                },
                Type::Decimal,
            ) => {
                let (coefficient, exponent) = codegen_decimal_literal(value.text())?;
                let ty = self.llvm_type(&Type::Decimal).into_struct_type();
                Ok(ty
                    .const_named_struct(&[
                        self.const_i128_value(coefficient).into(),
                        self.context
                            .i32_type()
                            .const_int(exponent as u64, true)
                            .into(),
                    ])
                    .into())
            }
            (
                Expr {
                    kind: ExprKind::FloatLit(value),
                    ..
                },
                Type::F32,
            ) => Ok(const_float_literal(self.context.f32_type(), value).into()),
            (
                Expr {
                    kind: ExprKind::FloatLit(value),
                    ..
                },
                Type::F64,
            ) => Ok(const_float_literal(self.context.f64_type(), value).into()),
            (
                Expr {
                    kind: ExprKind::FloatLit(value),
                    ..
                },
                Type::F128,
            ) => Ok(const_float_literal(self.context.f128_type(), value).into()),
            (_, Type::Ref(inner) | Type::MutRef(inner) | Type::Readonly(inner)) => {
                self.emit_expr_as(expr, inner)
            }
            (
                Expr {
                    kind: ExprKind::Null | ExprKind::None,
                    ..
                },
                Type::Optional(_),
            ) => Ok(self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .const_null()
                .into()),
            (_, Type::Optional(_))
                if self
                    .expr_type_hint(expr)
                    .as_ref()
                    .is_some_and(|actual| actual == expected) =>
            {
                self.emit_expr(expr)
            }
            (_, Type::Optional(inner))
                if !matches!(expr.kind(), ExprKind::Null | ExprKind::None) =>
            {
                let value = self.emit_expr_as(expr, inner)?;
                // The value being boxed may already carry its own pending
                // registration (an object literal with an owned optional
                // field, most commonly), taking it here and re-registering
                // it against the box itself (`ReleasePlan::Box`) keeps the
                // existing identity-based forget/transfer machinery able to
                // find it afterward. Left on the pre-box value instead, it
                // became an orphaned entry nothing downstream could ever
                // match by identity again, see `ReleasePlan::Box`'s own
                // doc comment for the corruption this closes.
                let inner_plan = self.take_owned_native_result(value);
                let storage = self.emit_optional_box(value, inner)?;
                if let Some(plan) = inner_plan {
                    self.record_owned_native_result_with(
                        storage.into(),
                        Type::Optional(inner.clone()),
                        crate::ReleasePlan::Box(Box::new(plan)),
                    );
                }
                Ok(storage.into())
            }
            _ => {
                // The source type has to travel with the value: without it the
                // range check reads the bits as a signed integer of their width,
                // and an unsigned value with its top bit set, `u32.MAX`, looks
                // like `-1` and trips a bogus out-of-range abort.
                let source = self.expr_type_hint(expr);
                let value = self.emit_expr(expr)?;
                self.coerce_value_with_source(expr, value, source.as_ref(), expected)
            }
        }
    }

    pub(super) fn coerce_value(
        &mut self,
        value: BasicValueEnum<'ctx>,
        expected: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        self.coerce_value_with_source(&Expr::synthetic(ExprKind::Null), value, None, expected)
    }

    /// Moves `value` into the heap storage an optional payload lives in. An
    /// optional is a nullable pointer to a boxed payload, so a present value is
    /// always behind one allocation.
    /// Wraps a native "pointer, or null when absent" result in the ordinary
    /// `T?` box.
    ///
    /// `tyrus_mutex_try_lock` and the two `RwLock` try-methods hand back the
    /// acquired guard's own pointer, or null. That was described at those call
    /// sites as "exactly the `Optional<Guard>` representation already", and it
    /// is not one: a `T?` here is a heap box holding the payload, that is what
    /// `emit_optional_box` builds and what every consumer of an optional
    /// dereferences. There is no null-pointer optimization for this shape.
    ///
    /// Handing a bare guard pointer to `emit_async_clone_value_into`'s optional
    /// arm therefore made it read the *first field* of the guard struct, which
    /// is the `RwLock` pointer, and store that as if it were the guard. The
    /// frame's drop glue then unlocked a `TyrusRwLock` as a
    /// `TyrusRwLockWriteGuard`, dropping a permit that was never there:
    /// `fetch_sub` on `0x2`, a segfault from a nine-line program, on every run.
    ///
    /// The absent case stays a plain null rather than a box holding null, which
    /// is what every presence test in the compiler already checks for.
    fn emit_optional_pointer_box(
        &mut self,
        value: BasicValueEnum<'ctx>,
        inner: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: optional pointer box outside a function")?;
        let present_block = self
            .context
            .append_basic_block(function, "optional.handle.present");
        let empty_block = self
            .context
            .append_basic_block(function, "optional.handle.empty");
        let merge_block = self
            .context
            .append_basic_block(function, "optional.handle.merge");
        let present = self
            .builder
            .build_is_not_null(value.into_pointer_value(), "optional.handle.is_present")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(present, present_block, empty_block)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(present_block);
        let boxed = self.emit_optional_box(value, inner)?;
        let present_end = self.builder.get_insert_block().unwrap();
        self.builder
            .build_unconditional_branch(merge_block)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(empty_block);
        self.builder
            .build_unconditional_branch(merge_block)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(merge_block);
        let result = self
            .builder
            .build_phi(pointer, "optional.handle")
            .map_err(|error| error.to_string())?;
        result.add_incoming(&[(&boxed, present_end), (&pointer.const_null(), empty_block)]);
        let result = result.as_basic_value();
        self.record_owned_native_result_with(
            result,
            Type::Optional(Box::new(inner.clone())),
            crate::ReleasePlan::Value,
        );
        Ok(result)
    }

    /// Reads the payload of a field an enclosing condition proved present.
    ///
    /// The checker types such a read as the payload, so the value has to be one
    /// too. The field itself holds the boxed optional, a pointer that is null
    /// when absent, and handing that pointer on where a value is expected is
    /// how a checker-only narrowing produces invalid IR.
    fn emit_narrowed_field_payload(
        &mut self,
        expr: &Expr,
        object_type: &Type,
        field: &str,
        extracted: BasicValueEnum<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let Some(path) = super::statements::codegen_expression_path(expr) else {
            return Ok(extracted);
        };
        if !self.path_is_narrowed(&path) {
            return Ok(extracted);
        }
        let Some(Type::Optional(inner)) = self.field_type_on(object_type, field) else {
            return Ok(extracted);
        };
        if !extracted.is_pointer_value() {
            return Ok(extracted);
        }
        self.builder
            .build_load(
                self.llvm_type(&inner),
                extracted.into_pointer_value(),
                "narrowed.field.payload",
            )
            .map_err(|error| error.to_string())
    }

    pub(super) fn emit_optional_box(
        &mut self,
        value: BasicValueEnum<'ctx>,
        inner: &Type,
    ) -> Result<PointerValue<'ctx>, String> {
        let size = self
            .llvm_type(inner)
            .size_of()
            .ok_or_else(|| format!("error: optional type `{inner}` has no native size"))?;
        let (malloc, size) = self.declare_malloc(size);
        let storage = self
            .builder
            .build_call(malloc, &[size.into()], "optional_storage")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.builder.build_store(storage, value).unwrap();
        // Ownership is deliberately *not* registered here, even though the
        // header is exactly as freeable as `OptionalFieldAccess`'s (`Value`
        // would be the right plan). This helper is shared across call sites
        // with different control flow around them, and at least two of them,
        // `emit_checked_payload_cast`'s numeric-range branch, and whatever
        // built `&&=`/`||=`/`??=`'s short-circuit assignment value, use this
        // box's result *inside* a conditional branch that a caller further
        // merges into an outer phi. Registering the pre-merge value here
        // reproduced the original Phase 3 blocker: a release recorded before a
        // merge does not dominate a later free of it. Two attempts at a
        // supposedly-safe single call site each aborted a different IR
        // snapshot test with "Instruction does not dominate all uses" before
        // this was reverted to leaving the box unregistered, the flat, non-
        // scaling leak this leaves is `emit_optional_box`'s own gap, still
        // open, tracked in `tests/leaks/known/optional-chain.tyr`.
        Ok(storage)
    }

    /// A 128-bit constant, built word by word because `const_int` only carries 64
    /// bits and the bounds of `i128`/`u128` do not fit in one word.
    fn const_i128(&self, value: i128) -> IntValue<'ctx> {
        let bits = value as u128;
        let low = (bits & u128::from(u64::MAX)) as u64;
        let high = (bits >> 64) as u64;
        self.context
            .i128_type()
            .const_int_arbitrary_precision(&[low, high])
    }

    /// Lowers `value as T?` when both sides are numeric. A fallible cast never
    /// wraps around or truncates: a number outside the range of `T` becomes
    /// absence, and an absent source stays absent. Returns `None` when the cast
    /// is not numeric or is an identity cast between optionals, leaving those to
    /// plain coercion.
    fn emit_fallible_numeric_cast(
        &mut self,
        expr: &Expr,
        source: Option<&Type>,
        target: &Type,
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let source = transparent_codegen_type(source?);
        let (source_optional, payload) = match source {
            Type::Optional(inner) => (true, transparent_codegen_type(inner).clone()),
            other => (false, other.clone()),
        };
        // `as char?` is fallible for the same reason `as u8?` is: the value may
        // not be one the target can hold. A `char` source is a code point, so it
        // converts out like an integer.
        let castable = |ty: &Type| is_numeric_type(ty) || matches!(ty, Type::Char);
        if !castable(&payload) || !castable(target) {
            return None;
        }
        if source_optional && &payload == transparent_codegen_type(target) {
            return None;
        }
        Some(self.emit_fallible_numeric_cast_inner(expr, &payload, source_optional, target))
    }

    fn emit_fallible_numeric_cast_inner(
        &mut self,
        expr: &Expr,
        payload: &Type,
        source_optional: bool,
        target: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if !source_optional {
            let value = self.emit_expr_as(expr, payload)?;
            return Ok(self
                .emit_checked_payload_cast(value, payload, target)?
                .into());
        }

        let pointer_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let optional = self.emit_expr(expr)?.into_pointer_value();
        // `expr` may itself be a freshly boxed, still-pending temporary, a
        // direct `parseInt(...) as i32?`, most commonly, in which case this
        // is the only place left to free that box once the value inside it
        // has been read out. A bound variable's own box is never pending
        // here (already transferred to its own binding), so this correctly
        // leaves it alone.
        let source_plan = self.take_owned_native_result(optional.into());
        let source_ty = Type::Optional(Box::new(payload.clone()));
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("internal: fallible cast outside function");
        let present_block = self.context.append_basic_block(function, "cast.present");
        let absent_block = self.context.append_basic_block(function, "cast.absent");
        let done_block = self.context.append_basic_block(function, "cast.done");

        let is_absent = self
            .builder
            .build_is_null(optional, "cast.is_absent")
            .unwrap();
        self.builder
            .build_conditional_branch(is_absent, absent_block, present_block)
            .unwrap();

        self.builder.position_at_end(present_block);
        let loaded = self
            .builder
            .build_load(self.llvm_type(payload), optional, "cast.payload")
            .unwrap();
        // Free only after the value has been read out of it.
        if let Some(plan) = &source_plan {
            self.emit_owned_native_release(optional.into(), &source_ty, plan);
        }
        let converted = self.emit_checked_payload_cast(loaded, payload, target)?;
        let present_end = self.builder.get_insert_block().unwrap();
        self.builder.build_unconditional_branch(done_block).unwrap();

        self.builder.position_at_end(absent_block);
        // `optional` is null here, freeing it is a safe no-op, and this is
        // the only path that ever reaches this block, so it is exactly once.
        if let Some(plan) = &source_plan {
            self.emit_owned_native_release(optional.into(), &source_ty, plan);
        }
        self.builder.build_unconditional_branch(done_block).unwrap();

        self.builder.position_at_end(done_block);
        let result = self.builder.build_phi(pointer_type, "cast.result").unwrap();
        result.add_incoming(&[
            (&converted, present_end),
            (&pointer_type.const_null(), absent_block),
        ]);
        Ok(result.as_basic_value())
    }

    /// Converts a present payload to `target` and boxes it, or produces a null
    /// pointer when the value does not fit. The conversion itself is emitted
    /// behind the range check, so an out-of-range value never reaches an
    /// `fptosi`/`fptoui` that would make it poison.
    fn emit_checked_payload_cast(
        &mut self,
        value: BasicValueEnum<'ctx>,
        source: &Type,
        target: &Type,
    ) -> Result<PointerValue<'ctx>, String> {
        let Some(fits) = self.numeric_cast_fits(value, source, target) else {
            let converted = self.numeric_cast_convert(value, source, target)?;
            return self.emit_optional_box(converted, target);
        };

        let pointer_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("internal: fallible cast outside function");
        let fits_block = self.context.append_basic_block(function, "cast.fits");
        let empty_block = self.context.append_basic_block(function, "cast.empty");
        let merge_block = self.context.append_basic_block(function, "cast.merge");
        self.builder
            .build_conditional_branch(fits, fits_block, empty_block)
            .unwrap();

        self.builder.position_at_end(fits_block);
        let converted = self.numeric_cast_convert(value, source, target)?;
        let boxed = self.emit_optional_box(converted, target)?;
        let fits_end = self.builder.get_insert_block().unwrap();
        self.builder
            .build_unconditional_branch(merge_block)
            .unwrap();

        self.builder.position_at_end(empty_block);
        self.builder
            .build_unconditional_branch(merge_block)
            .unwrap();

        self.builder.position_at_end(merge_block);
        let result = self.builder.build_phi(pointer_type, "cast.value").unwrap();
        result.add_incoming(&[
            (&boxed, fits_end),
            (&pointer_type.const_null(), empty_block),
        ]);
        Ok(result.as_basic_value().into_pointer_value())
    }

    /// An `i1` telling whether `value` survives the conversion to `target`.
    /// `None` means every value of the source type fits, so no check is needed:
    /// widening an integer, and any conversion that produces a float.
    /// Whether `value` is a Unicode scalar value, i.e. something a `char` may
    /// hold: inside `0..=0x10FFFF` and not a surrogate (`0xD800..=0xDFFF`). The
    /// comparison happens at 64 bits so a negative source is caught rather than
    /// wrapping into range.
    fn emit_char_fits(&self, value: IntValue<'ctx>, source: &Type) -> IntValue<'ctx> {
        let i64_type = self.context.i64_type();
        let widened = if is_unsigned_int_type(source) {
            self.builder
                .build_int_z_extend(value, i64_type, "char.widened")
                .unwrap()
        } else {
            self.builder
                .build_int_s_extend(value, i64_type, "char.widened")
                .unwrap()
        };
        let at_least = self
            .builder
            .build_int_compare(
                IntPredicate::SGE,
                widened,
                i64_type.const_int(0, false),
                "char.min",
            )
            .unwrap();
        let at_most = self
            .builder
            .build_int_compare(
                IntPredicate::SLE,
                widened,
                i64_type.const_int(0x10_FFFF, false),
                "char.max",
            )
            .unwrap();
        let above_surrogates = self
            .builder
            .build_int_compare(
                IntPredicate::SGE,
                widened,
                i64_type.const_int(0xD800, false),
                "char.surrogate.low",
            )
            .unwrap();
        let below_surrogates = self
            .builder
            .build_int_compare(
                IntPredicate::SLE,
                widened,
                i64_type.const_int(0xDFFF, false),
                "char.surrogate.high",
            )
            .unwrap();
        let is_surrogate = self
            .builder
            .build_and(above_surrogates, below_surrogates, "char.surrogate")
            .unwrap();
        let not_surrogate = self
            .builder
            .build_not(is_surrogate, "char.not_surrogate")
            .unwrap();
        let in_range = self
            .builder
            .build_and(at_least, at_most, "char.in_range")
            .unwrap();
        self.builder
            .build_and(in_range, not_surrogate, "char.fits")
            .unwrap()
    }

    fn numeric_cast_fits(
        &self,
        value: BasicValueEnum<'ctx>,
        source: &Type,
        target: &Type,
    ) -> Option<IntValue<'ctx>> {
        // A `char` carries a code point, so as a *source* it behaves like the
        // 32-bit unsigned integer it is.
        let char_source = matches!(transparent_codegen_type(source), Type::Char);
        let source = if char_source { &Type::U32 } else { source };
        // As a *target* it accepts only Unicode scalar values: within
        // `0..=0x10FFFF`, and never a surrogate.
        if matches!(transparent_codegen_type(target), Type::Char) && is_integer_type(source) {
            return Some(self.emit_char_fits(value.into_int_value(), source));
        }
        if is_integer_type(source) && is_integer_type(target) {
            let (source_min, source_max) = int_type_bounds(source)?;
            let (target_min, target_max) = int_type_bounds(target)?;
            let below = source_min < target_min;
            let above = match (source_max, target_max) {
                (_, None) => false,
                (None, Some(_)) => true,
                (Some(source_max), Some(target_max)) => source_max > target_max,
            };
            if !below && !above {
                return None;
            }
            let value = value.into_int_value();
            let unsigned = is_unsigned_int_type(source);
            let widened = if unsigned {
                self.builder
                    .build_int_z_extend(value, self.context.i128_type(), "cast.widened")
                    .unwrap()
            } else {
                self.builder
                    .build_int_s_extend(value, self.context.i128_type(), "cast.widened")
                    .unwrap()
            };
            // An unsigned source is never below a target minimum, which is at
            // most zero, so `below` already implies a signed source.
            let at_least = below.then(|| {
                self.builder
                    .build_int_compare(
                        IntPredicate::SGE,
                        widened,
                        self.const_i128(target_min),
                        "cast.min",
                    )
                    .unwrap()
            });
            let at_most = target_max.filter(|_| above).map(|target_max| {
                let predicate = if unsigned {
                    IntPredicate::ULE
                } else {
                    IntPredicate::SLE
                };
                self.builder
                    .build_int_compare(predicate, widened, self.const_i128(target_max), "cast.max")
                    .unwrap()
            });
            return match (at_least, at_most) {
                (Some(at_least), Some(at_most)) => Some(
                    self.builder
                        .build_and(at_least, at_most, "cast.fits")
                        .unwrap(),
                ),
                (Some(only), None) | (None, Some(only)) => Some(only),
                (None, None) => None,
            };
        }

        if is_float_type(source) && is_integer_type(target) {
            let bits = int_type_bits(target)?;
            let value = value.into_float_value();
            let float_type = value.get_type();
            // The bounds are exclusive powers of two, exactly representable in
            // binary floating point, so the check never rounds a value into or
            // out of range. A `NaN` fails both ordered comparisons and becomes
            // absence.
            let (low, high) = if is_unsigned_int_type(target) {
                (0.0, 2.0_f64.powi(bits as i32))
            } else {
                let magnitude = 2.0_f64.powi(bits as i32 - 1);
                (-magnitude, magnitude)
            };
            let at_least = self
                .builder
                .build_float_compare(
                    inkwell::FloatPredicate::OGE,
                    value,
                    float_type.const_float(low),
                    "cast.min",
                )
                .unwrap();
            let below_high = self
                .builder
                .build_float_compare(
                    inkwell::FloatPredicate::OLT,
                    value,
                    float_type.const_float(high),
                    "cast.max",
                )
                .unwrap();
            return Some(
                self.builder
                    .build_and(at_least, below_high, "cast.fits")
                    .unwrap(),
            );
        }

        None
    }

    /// The conversion itself, without the overflow trap that a plain narrowing
    /// cast inserts: the fallible cast has already branched on the range.
    fn numeric_cast_convert(
        &mut self,
        value: BasicValueEnum<'ctx>,
        source: &Type,
        target: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // A code point converts like the 32-bit unsigned integer it is, in both
        // directions; the range check above is what makes the inbound one safe.
        let char_source = matches!(transparent_codegen_type(source), Type::Char);
        let source = if char_source { &Type::U32 } else { source };
        let char_target = matches!(transparent_codegen_type(target), Type::Char);
        let target = if char_target { &Type::U32 } else { target };
        let unsigned = is_unsigned_int_type(source);
        if is_integer_type(source) && is_integer_type(target) {
            let value = value.into_int_value();
            let target_type = self.llvm_type(target).into_int_type();
            let source_bits = value.get_type().get_bit_width();
            let target_bits = target_type.get_bit_width();
            if source_bits > target_bits {
                return Ok(self
                    .builder
                    .build_int_truncate(value, target_type, "cast.truncate")
                    .unwrap()
                    .into());
            }
            if source_bits < target_bits {
                return Ok(if unsigned {
                    self.builder
                        .build_int_z_extend(value, target_type, "cast.zextend")
                        .unwrap()
                        .into()
                } else {
                    self.builder
                        .build_int_s_extend(value, target_type, "cast.sextend")
                        .unwrap()
                        .into()
                });
            }
            return Ok(value.into());
        }

        if is_float_type(source) && is_integer_type(target) {
            let value = value.into_float_value();
            let target_type = self.llvm_type(target).into_int_type();
            return Ok(if is_unsigned_int_type(target) {
                self.builder
                    .build_float_to_unsigned_int(value, target_type, "cast.float_to_uint")
                    .unwrap()
                    .into()
            } else {
                self.builder
                    .build_float_to_signed_int(value, target_type, "cast.float_to_int")
                    .unwrap()
                    .into()
            });
        }

        self.coerce_value_with_source(
            &Expr::synthetic(ExprKind::Null),
            value,
            Some(source),
            target,
        )
    }

    fn emit_integer_to_decimal(
        &mut self,
        value: IntValue<'ctx>,
        source: &Type,
    ) -> BasicValueEnum<'ctx> {
        const MAX_COEFFICIENT: i128 = 9_999_999_999_999_999_999_999_999_999_999_999;
        self.emit_integer_cast_range_check(value, Some(source), &Type::I128);
        let coefficient = self
            .numeric_cast_convert(value.into(), source, &Type::I128)
            .expect("integer-to-decimal conversion must lower to i128")
            .into_int_value();
        let max = self.const_i128_value(MAX_COEFFICIENT);
        let min = self.const_i128_value(-MAX_COEFFICIENT);
        let below = self
            .builder
            .build_int_compare(IntPredicate::SLT, coefficient, min, "decimal.cast.below")
            .unwrap();
        let above = self
            .builder
            .build_int_compare(IntPredicate::SGT, coefficient, max, "decimal.cast.above")
            .unwrap();
        let out_of_range = self
            .builder
            .build_or(below, above, "decimal.cast.range")
            .unwrap();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("internal: decimal cast outside function");
        let error_block = self
            .context
            .append_basic_block(function, "decimal.cast.error");
        let ok_block = self.context.append_basic_block(function, "decimal.cast.ok");
        self.builder
            .build_conditional_branch(out_of_range, error_block, ok_block)
            .unwrap();
        self.builder.position_at_end(error_block);
        self.emit_runtime_panic("tyrus runtime error: value out of range for `decimal`");
        self.builder.position_at_end(ok_block);
        let decimal = self.llvm_type(&Type::Decimal).into_struct_type();
        let value = self
            .builder
            .build_insert_value(
                decimal.get_undef(),
                coefficient,
                0,
                "decimal.cast.coefficient",
            )
            .unwrap();
        self.builder
            .build_insert_value(
                value.into_struct_value(),
                self.context.i32_type().const_zero(),
                1,
                "decimal.cast.exponent",
            )
            .unwrap()
            .into_struct_value()
            .into()
    }

    fn emit_decimal_to_integer(
        &mut self,
        value: StructValue<'ctx>,
        target: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let decimal = self.llvm_type(&Type::Decimal);
        let slot = self
            .builder
            .build_alloca(decimal, "decimal.to_int.value")
            .unwrap();
        self.builder.build_store(slot, value).unwrap();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let convert = self.declare_libc_fn(
            "tyrus_decimal_to_i128",
            &[pointer.into()],
            Some(self.context.i128_type().into()),
        );
        let integer = self
            .builder
            .build_call(convert, &[slot.into()], "decimal.to_int")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        self.coerce_value_with_source(
            &Expr::synthetic(ExprKind::Null),
            integer,
            Some(&Type::I128),
            target,
        )
    }

    pub(super) fn coerce_value_with_source(
        &mut self,
        _expr: &Expr,
        value: BasicValueEnum<'ctx>,
        source: Option<&Type>,
        expected: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // `char` conversions. Out of a `char` they are infallible: the code point
        // is already valid, and it renders as text or widens as an integer. Into
        // a `char` they are checked, because not every integer is a code point.
        if let Some(source_ty) = source {
            if matches!(transparent_codegen_type(expected), Type::Decimal)
                && value.is_int_value()
                && is_integer_type(source_ty)
            {
                return Ok(self.emit_integer_to_decimal(value.into_int_value(), source_ty));
            }
            if is_integer_type(expected)
                && value.is_struct_value()
                && matches!(transparent_codegen_type(source_ty), Type::Decimal)
            {
                return self.emit_decimal_to_integer(value.into_struct_value(), expected);
            }
            let source_is_char = matches!(transparent_codegen_type(source_ty), Type::Char);
            if source_is_char && value.is_int_value() {
                if matches!(transparent_codegen_type(expected), Type::Str) {
                    let text = self.emit_format_char(value.into_int_value());
                    self.record_owned_native_result(text.into(), Type::Str);
                    return Ok(text.into());
                }
                if is_integer_type(expected) {
                    return self.coerce_value_with_source(_expr, value, Some(&Type::U32), expected);
                }
            }
            if matches!(transparent_codegen_type(expected), Type::Char)
                && value.is_int_value()
                && is_integer_type(source_ty)
            {
                self.emit_char_range_check(value.into_int_value(), source_ty);
                return self.numeric_cast_convert(value, source_ty, expected);
            }
        }
        let source_unsigned = source.is_some_and(is_unsigned_int_type);
        let target_unsigned = is_unsigned_int_type(expected);
        match expected {
            ty if is_integer_type(ty) && value.is_int_value() => {
                let value = value.into_int_value();
                let target = self.llvm_type(ty).into_int_type();
                let source_bits = value.get_type().get_bit_width();
                let target_bits = target.get_bit_width();
                // A cast that keeps the width can still lose the value when the
                // signedness changes, so the check does not depend on narrowing.
                self.emit_integer_cast_range_check(value, source, ty);
                if source_bits < target_bits {
                    if source_unsigned {
                        Ok(self
                            .builder
                            .build_int_z_extend(value, target, "int_zextend")
                            .unwrap()
                            .into())
                    } else {
                        Ok(self
                            .builder
                            .build_int_s_extend(value, target, "int_sextend")
                            .unwrap()
                            .into())
                    }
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
            ty if is_float_type(ty) && value.is_float_value() => {
                let value = value.into_float_value();
                let target = self.llvm_type(ty).into_float_type();
                if value.get_type() == target {
                    Ok(value.into())
                } else if target.get_bit_width() > value.get_type().get_bit_width() {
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
            ty if is_float_type(ty) && value.is_int_value() => {
                let int_val = value.into_int_value();
                let target = self.llvm_type(ty).into_float_type();
                if source_unsigned {
                    Ok(self
                        .builder
                        .build_unsigned_int_to_float(int_val, target, "uint_to_float")
                        .unwrap()
                        .into())
                } else {
                    Ok(self
                        .builder
                        .build_signed_int_to_float(int_val, target, "int_to_float")
                        .unwrap()
                        .into())
                }
            }
            ty if is_integer_type(ty) && value.is_float_value() => {
                let float_val = value.into_float_value();
                let target = self.llvm_type(ty).into_int_type();
                if target_unsigned {
                    Ok(self
                        .builder
                        .build_float_to_unsigned_int(float_val, target, "float_to_uint")
                        .unwrap()
                        .into())
                } else {
                    Ok(self
                        .builder
                        .build_float_to_signed_int(float_val, target, "float_to_int")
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

    /// Renders a scalar interpolated in a template literal as a string value,
    /// matching `console.log` formatting: `boolean` as `true`/`false`, floats via
    /// `tyrus_format_f64`, and integers widened to 128 bits (sign- or
    /// zero-extended per the type) and formatted by the runtime.
    pub(super) fn emit_template_value_string(
        &mut self,
        value: BasicValueEnum<'ctx>,
        hint: Option<&Type>,
    ) -> Result<StructValue<'ctx>, String> {
        // A string interpolated into a template is already a string: it is
        // handed back as-is, and the ownership bit it carries is what tells
        // the caller not to release it.
        if value.is_struct_value() && value.into_struct_value().get_type() == self.string_type() {
            return Ok(value.into_struct_value());
        }
        if value.is_float_value() {
            return Ok(self.emit_format_f64(value.into_float_value()));
        }
        if value.is_int_value() {
            let integer = value.into_int_value();
            // A `char` carries a code point, so it renders as its character.
            if matches!(hint.map(transparent_codegen_type), Some(Type::Char)) {
                return Ok(self.emit_format_char(integer));
            }
            let is_bool = matches!(hint.map(transparent_codegen_type), Some(Type::Bool))
                || integer.get_type().get_bit_width() == 1;
            if is_bool {
                let truthy = self
                    .const_string_abi("true", "template.bool.true")
                    .into_struct_value();
                let falsy = self
                    .const_string_abi("false", "template.bool.false")
                    .into_struct_value();
                return Ok(self
                    .builder
                    .build_select(integer, truthy, falsy, "template.bool")
                    .unwrap()
                    .into_struct_value());
            }
            let i128_type = self.context.i128_type();
            let unsigned = hint.is_some_and(is_unsigned_int_type);
            let (widened, formatter) = if unsigned {
                (
                    self.builder
                        .build_int_z_extend(integer, i128_type, "template.u128")
                        .unwrap(),
                    "tyrus_format_u128",
                )
            } else {
                (
                    self.builder
                        .build_int_s_extend(integer, i128_type, "template.i128")
                        .unwrap(),
                    "tyrus_format_i128",
                )
            };
            let format_fn =
                self.declare_libc_fn(formatter, &[i128_type.into()], Some(self.string_abi_type()));
            return Ok(self
                .builder
                .build_call(format_fn, &[widened.into()], "template.int")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_struct_value());
        }
        // A union's variant is a runtime fact, so rendering it is a dispatch on
        // the tag with a `phi` over what each arm produced. The arms disagree
        // about ownership, `"active"` is a pointer into read-only memory while
        // a rendered number is freshly allocated, and that is fine: the
        // ownership bit travels inside the `string` value itself, so the caller
        // releases what needs releasing without knowing which arm ran.
        if let Some(Type::Union(variants)) = hint.map(transparent_codegen_type) {
            return self.emit_template_union_string(value, variants);
        }
        Err(format!(
            "error: unsupported value in template interpolation (type `{}`)",
            hint.map(|ty| ty.to_string())
                .unwrap_or_else(|| "unknown".to_string())
        ))
    }

    /// Renders a union interpolated in a template literal, by dispatching on its
    /// tag and joining the arms with a `phi`.
    fn emit_template_union_string(
        &mut self,
        value: BasicValueEnum<'ctx>,
        variants: &[Type],
    ) -> Result<StructValue<'ctx>, String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: template union outside function")?;

        // The tag and the payload are read through `getelementptr`, and a value
        // that arrived by `extractvalue` has no address of its own.
        let slot = self
            .builder
            .build_alloca(self.union_llvm_type(variants), "template.union")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(slot, value)
            .map_err(|error| error.to_string())?;
        let tag = self.load_union_tag(variants, slot)?;

        let merge = self
            .context
            .append_basic_block(function, "template.union.merge");
        let mut arms = Vec::with_capacity(variants.len());
        let mut next_test = self
            .context
            .append_basic_block(function, "template.union.test.0");
        self.builder
            .build_unconditional_branch(next_test)
            .map_err(|error| error.to_string())?;

        for (index, variant) in variants.iter().enumerate() {
            let render = self
                .context
                .append_basic_block(function, &format!("template.union.render.{index}"));
            let miss = if index + 1 < variants.len() {
                self.context
                    .append_basic_block(function, &format!("template.union.test.{}", index + 1))
            } else {
                // The tag always names one of the variants, so the last miss is
                // unreachable. It still needs a block, and an empty string is
                // the answer that cannot make anything worse if it ever runs.
                self.context
                    .append_basic_block(function, "template.union.unreachable")
            };
            self.builder.position_at_end(next_test);
            let matches = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    self.context.i8_type().const_int(index as u64, false),
                    &format!("template.union.is.{index}"),
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_conditional_branch(matches, render, miss)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(render);
            let payload = self.load_union_payload(
                variants,
                slot,
                variant,
                &format!("template.union.value.{index}"),
            )?;
            let rendered = self.emit_template_value_string(payload, Some(variant))?;
            // Rendering a variant may have opened blocks of its own; the `phi`
            // has to name the block control actually leaves from.
            let incoming = self
                .builder
                .get_insert_block()
                .ok_or("internal: template union arm left no block")?;
            self.builder
                .build_unconditional_branch(merge)
                .map_err(|error| error.to_string())?;
            arms.push((rendered, incoming));
            next_test = miss;
        }

        self.builder.position_at_end(next_test);
        let empty = self.const_string_abi("", "template.union.empty");
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;
        arms.push((empty.into_struct_value(), next_test));

        self.builder.position_at_end(merge);
        let phi = self
            .builder
            .build_phi(self.string_type(), "template.union.text")
            .map_err(|error| error.to_string())?;
        for (rendered, block) in &arms {
            phi.add_incoming(&[(rendered as &dyn inkwell::values::BasicValue, *block)]);
        }
        Ok(phi.as_basic_value().into_struct_value())
    }

    /// Emits `String(x)`, `Number(s)`, `parseInt(s)` and `parseFloat(s)`.
    /// Returns `Ok(None)` for any other callee so normal call handling proceeds.
    /// Emits `assert(cond, message?)` and `assertEqual(a, b)`: on failure they
    /// throw a string, except in a runnable test callback where the test
    /// runner records the failure and continues with the remaining assertions.
    fn emit_assert_builtin(
        &mut self,
        callee: &str,
        args: &[Expr],
        span: tyrus_core::span::Span,
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        if callee == "assertThrows" {
            return self.emit_assert_throws(args, span).map(Some);
        }
        let (condition, default_message): (Expr, &str) = match callee {
            "assert" => (args[0].clone(), "assertion failed"),
            "assertEqual" => (
                Expr::synthetic(ExprKind::BinOp {
                    op: tyrus_core::ast::BinOp::Eq,
                    left: Box::new(args[0].clone()),
                    right: Box::new(args[1].clone()),
                }),
                "assertEqual failed: values are not equal",
            ),
            _ => return Ok(None),
        };
        let message = match (callee, args.get(1)) {
            ("assert", Some(message)) => message.clone(),
            _ => Expr::synthetic(ExprKind::StrLit(default_message.to_string())),
        };
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "internal: assert outside a function".to_string())?;
        let passed = self.emit_expr_as(&condition, &Type::Bool)?.into_int_value();
        let fail = self.context.append_basic_block(function, "assert.fail");
        let cont = self.context.append_basic_block(function, "assert.cont");
        self.builder
            .build_conditional_branch(passed, cont, fail)
            .unwrap();
        // In a runnable test, keep executing so all failed assertions can be
        // reported together. Everywhere else, an assertion still throws.
        self.builder.position_at_end(fail);
        if self.capture_test_assertions && !span.is_dummy() {
            let message = self.emit_expr_as(&message, &Type::Str)?.into_struct_value();
            let owns_message = self.forget_owned_native_result(message.into());
            let offset = self.context.i64_type().const_int(span.start as u64, false);
            let record = self.declare_libc_fn(
                "tyrus_test_record_assertion_failure",
                &[self.string_abi_type(), self.context.i64_type().into()],
                None,
            );
            self.builder
                .build_call(
                    record,
                    &[message.into(), offset.into()],
                    "assert.record_failure",
                )
                .map_err(|error| error.to_string())?;
            if owns_message {
                self.emit_string_release(message)?;
            }
            self.builder
                .build_unconditional_branch(cont)
                .map_err(|error| error.to_string())?;
        } else {
            self.emit_throw(&message, function)?;
        }
        self.builder.position_at_end(cont);
        Ok(Some(self.context.i32_type().const_zero().into()))
    }

    /// `panic(message)`, recognized only as a bare statement (see
    /// `check_panic_statement` in the type checker and `StmtKind::Expr` in
    /// `statements.rs` for why). Unconditionally reports `message` on stderr
    /// and aborts through `tyrus_panic_user`, then terminates the current
    /// block with `unreachable`, mirrors the `tyrus_panic_validation` call
    /// site in `validators.rs`, the closest existing precedent for aborting
    /// on a dynamic (non-`'static`) message.
    pub(super) fn emit_panic_builtin(&mut self, args: &[Expr]) -> Result<(), String> {
        let message = args
            .first()
            .ok_or_else(|| "error: `panic` expects 1 argument, found 0".to_string())?;
        let message = self.emit_expr_as(message, &Type::Str)?.into_struct_value();
        let panic_fn = self.declare_libc_fn("tyrus_panic_user", &[self.string_abi_type()], None);
        self.builder
            .build_call(panic_fn, &[message.into()], "")
            .unwrap();
        self.builder.build_unreachable().unwrap();
        Ok(())
    }

    /// `assertThrows(fn)` and `assertThrows(fn, expectedMessage)`.
    ///
    /// Lowered as a real `try`/`catch` over a call to `fn`, so it reuses the
    /// ordinary error path instead of a second mechanism: a flag is set in the
    /// `catch`, and after the block an `assert` requires it. When a message is
    /// given, the caught `string` is compared inside the `catch`, which is the
    /// only place the value is in scope.
    fn emit_assert_throws(
        &mut self,
        args: &[Expr],
        span: tyrus_core::span::Span,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "internal: assertThrows outside a function".to_string())?;
        let ExprKind::Ident(name) = args[0].kind() else {
            return Err("internal: assertThrows argument is not a function name".to_string());
        };
        let thrown = self
            .fn_throws
            .get(name)
            .and_then(|types| types.first())
            .cloned()
            .ok_or_else(|| format!("internal: `{name}` declares no thrown type"))?;

        // Unique per call site: two assertions in one function must not share
        // a slot.
        let id = self.next_assert_throws_id;
        self.next_assert_throws_id += 1;
        let flag = format!("__tyrus_threw_{id}");
        let caught = format!("__tyrus_caught_{id}");

        let mut catch_body = vec![Stmt::synthetic(StmtKind::Assign {
            name: flag.clone(),
            op: tyrus_core::ast::AssignOp::Assign,
            value: Expr::synthetic(ExprKind::BoolLit(true)),
        })];
        if let Some(expected) = args.get(1) {
            // The message check runs inside the `catch`, where the thrown
            // value is bound, and fails with the same assertion machinery.
            catch_body.push(Stmt::synthetic(StmtKind::Expr(Expr::new(
                ExprKind::FnCall {
                    callee: "assert".to_string(),
                    type_args: Vec::new(),
                    args: vec![
                        Expr::synthetic(ExprKind::BinOp {
                            op: tyrus_core::ast::BinOp::Eq,
                            left: Box::new(Expr::synthetic(ExprKind::Ident(caught.clone()))),
                            right: Box::new(expected.clone()),
                        }),
                        Expr::synthetic(ExprKind::StrLit(format!(
                            "assertThrows failed: `{name}` threw a different message"
                        ))),
                    ],
                },
                span,
            ))));
        }

        let statements = vec![
            Stmt::synthetic(StmtKind::VarDecl {
                mutable: true,
                name: flag.clone(),
                ty: Type::Bool,
                value: Some(Expr::synthetic(ExprKind::BoolLit(false))),
                onfail: None,
            }),
            Stmt::synthetic(StmtKind::TryCatch {
                try_body: vec![Stmt::synthetic(StmtKind::Expr(Expr::synthetic(
                    ExprKind::FnCall {
                        callee: name.clone(),
                        type_args: Vec::new(),
                        args: Vec::new(),
                    },
                )))],
                catch_binding: caught,
                catch_type: thrown,
                catch_type_span: tyrus_core::span::Span::DUMMY,
                catch_body,
                finally_body: None,
            }),
            Stmt::synthetic(StmtKind::Expr(Expr::new(
                ExprKind::FnCall {
                    callee: "assert".to_string(),
                    type_args: Vec::new(),
                    args: vec![
                        Expr::synthetic(ExprKind::Ident(flag)),
                        Expr::synthetic(ExprKind::StrLit(format!(
                            "assertThrows failed: `{name}` did not throw"
                        ))),
                    ],
                },
                span,
            ))),
        ];

        // The generated bindings live in their own scope so repeated calls and
        // user names cannot collide.
        self.push_scope();
        for statement in &statements {
            self.emit_stmt(statement, function)?;
        }
        self.pop_scope();
        Ok(self.context.i32_type().const_zero().into())
    }

    fn emit_conversion_builtin(
        &mut self,
        callee: &str,
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        let ptr = self.context.ptr_type(inkwell::AddressSpace::default());
        match callee {
            "String" => {
                let value = self.emit_expr(&args[0])?;
                let hint = self.expr_type_hint(&args[0]);
                let result = self.emit_template_value_string(value, hint.as_ref())?;
                // Only an integer, a float, or a `char` source builds a
                // fresh buffer here, a `string`/`boolean` source renders to
                // an alias (its own pointer, or a static `"true"`/`"false"`
                // constant).
                if hint.as_ref().is_some_and(|ty| {
                    let ty = transparent_codegen_type(ty);
                    is_integer_type(ty) || is_float_type(ty) || matches!(ty, Type::Char)
                }) {
                    self.record_owned_native_result(result.into(), Type::Str);
                }
                Ok(Some(result.into()))
            }
            "parseInt" | "parseFloat" | "Number" | "parseDecimal" => {
                let text = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                let function = match callee {
                    "parseInt" => "tyrus_parse_i64",
                    "parseFloat" => "tyrus_parse_f64_leading",
                    "parseDecimal" => "tyrus_parse_decimal",
                    _ => "tyrus_parse_f64_whole",
                };
                let parse_fn =
                    self.declare_libc_fn(function, &[self.string_abi_type()], Some(ptr.into()));
                // The runtime returns a boxed value or null, exactly the `T?`
                // (nullable pointer) representation. Nothing claimed this
                // box either, the default-width sibling of the annotated
                // `const x: i32? = parseInt(s)` path above.
                let result = self
                    .builder
                    .build_call(parse_fn, &[text.into()], callee)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                let target = match callee {
                    "parseInt" => Type::I64,
                    "parseDecimal" => Type::Decimal,
                    _ => Type::F64,
                };
                self.record_owned_native_result_with(
                    result,
                    Type::Optional(Box::new(target)),
                    crate::ReleasePlan::Value,
                );
                Ok(Some(result))
            }
            _ => Ok(None),
        }
    }

    fn emit_float_predicate_builtin(
        &mut self,
        callee: &str,
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        if callee != "isNaN" {
            return Ok(None);
        }
        let value = self.emit_expr(&args[0])?.into_float_value();
        let result = self
            .builder
            .build_float_compare(inkwell::FloatPredicate::UNO, value, value, "is_nan")
            .map_err(|error| error.to_string())?;
        Ok(Some(result.into()))
    }

    pub(super) fn emit_template_literal(
        &mut self,
        parts: &[TemplatePart],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Every part becomes a string value, then all of them are joined in a
        // single allocation. The lengths travel with the values, so there is
        // no measuring pass and no format string: what used to be two
        // `snprintf` calls over `%s` placeholders, which also cut the result
        // short at the first NUL byte any interpolated value happened to hold,
        // is now one copy per part.
        let mut pieces: Vec<StructValue<'ctx>> = Vec::with_capacity(parts.len());
        // Every rendering path except a plain string interpolation (which
        // hands back the interpolated value's own memory) and a `boolean`
        // (a static `"true"`/`"false"` constant) allocates a fresh, one-use
        // buffer purely to be copied into the joined result, and is released
        // as soon as that copy is made.
        let mut disposable_intermediates: Vec<StructValue<'ctx>> = Vec::new();

        for part in parts {
            match part {
                TemplatePart::Text(text) => pieces.push(self.const_string(text)),
                TemplatePart::Expr(expr, spec) => {
                    let value = self.emit_expr(expr)?;
                    let hint = self.expr_type_hint(expr);
                    // A format specifier picks a different rendering than the
                    // plain `console.log` rules, checked by the type checker
                    // to actually match the value's kind (float for `.Nf`,
                    // integer for `0Nd`), so the shape here is assumed, not
                    // re-validated.
                    let text = match spec {
                        Some(FormatSpec::FixedPoint(precision)) => {
                            let text = self
                                .emit_format_f64_precision(value.into_float_value(), *precision);
                            disposable_intermediates.push(text);
                            text
                        }
                        Some(FormatSpec::ZeroPadded(width)) => {
                            let text = self.emit_format_int_padded(
                                value.into_int_value(),
                                hint.as_ref(),
                                *width,
                            );
                            disposable_intermediates.push(text);
                            text
                        }
                        None => {
                            let text = self.emit_template_value_string(value, hint.as_ref())?;
                            // The ownership bit now says outright whether the
                            // rendered value carries its own buffer, so the
                            // release list no longer has to be derived from
                            // which branch produced it.
                            if !value.is_struct_value() {
                                disposable_intermediates.push(text);
                            }
                            text
                        }
                    };
                    pieces.push(text);
                }
            }
        }

        let joined = self.emit_string_join(&pieces, "template")?;
        for intermediate in disposable_intermediates {
            self.emit_string_release(intermediate)?;
        }
        // The joined buffer is a fresh allocation the caller now owns, the
        // same claim an allocating string method makes for itself right after
        // its own low-level call.
        self.record_owned_native_result(joined.into(), Type::Str);
        Ok(joined.into())
    }

    /// A named function used as a value becomes a closure `{ function, null }`.
    /// Returns `None` when `name` is not a known named function (so the caller
    /// falls back to its own error). The closure's function pointer is a thunk
    /// that adapts the environment-first closure ABI to the named function's
    /// plain signature, discarding the (always null) environment.
    pub(super) fn materialize_function_value(
        &mut self,
        name: &str,
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let (param_types, ret) = self.fn_signatures.get(name).cloned()?;
        let fn_val = *self.fns.get(name)?;
        Some((|| {
            let thunk = self.build_fn_value_thunk(name, fn_val, &param_types, &ret)?;
            let closure_type = self
                .llvm_type(&Type::Function {
                    params: param_types.clone(),
                    ret: Box::new(ret.clone()),
                })
                .into_struct_type();
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let mut closure = closure_type.get_undef();
            closure = self
                .builder
                .build_insert_value(
                    closure,
                    thunk.as_global_value().as_pointer_value(),
                    0,
                    "fnval.function",
                )
                .unwrap()
                .into_struct_value();
            closure = self
                .builder
                .build_insert_value(closure, pointer.const_null(), 1, "fnval.env")
                .unwrap()
                .into_struct_value();
            Ok(closure.into())
        })())
    }

    /// The closure-ABI thunk `__tyrus_fnval_<name>(env, args…)` that forwards to
    /// the named function `fn_val(args…)`. Generated once per function.
    fn build_fn_value_thunk(
        &mut self,
        name: &str,
        fn_val: FunctionValue<'ctx>,
        param_types: &[Type],
        ret: &Type,
    ) -> Result<FunctionValue<'ctx>, String> {
        let thunk_name = format!("__tyrus_fnval_{name}");
        if let Some(existing) = self.module.get_function(&thunk_name) {
            return Ok(existing);
        }
        let thunk_type = self.llvm_closure_fn_type(param_types, ret);
        let thunk = self.module.add_function(&thunk_name, thunk_type, None);
        let outer_block = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(thunk, "entry");
        self.builder.position_at_end(entry);
        // Skip the environment parameter (index 0) and forward the rest.
        let args: Vec<BasicMetadataValueEnum<'ctx>> = (0..param_types.len())
            .map(|index| thunk.get_nth_param(index as u32 + 1).unwrap().into())
            .collect();
        let call = self
            .builder
            .build_call(fn_val, &args, "fnval.call")
            .unwrap();
        if matches!(ret, Type::Void) {
            self.builder.build_return(None).unwrap();
        } else {
            let value = call
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| format!("internal: `{name}` thunk lost its return value"))?;
            self.builder.build_return(Some(&value)).unwrap();
        }
        if let Some(block) = outer_block {
            self.builder.position_at_end(block);
        }
        Ok(thunk)
    }

    pub(super) fn emit_arrow_fn(
        &mut self,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
        is_escaping: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if params
            .iter()
            .any(|parameter| matches!(parameter.ty, Type::Infer))
            || matches!(ret_type, Type::Infer)
        {
            return Err(
                "error: arrow function requires a contextual type for inferred parameters or return type"
                    .to_string(),
            );
        }
        let symbol = format!("__tyrus_arrow_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;

        let param_types: Vec<_> = params
            .iter()
            .map(|param| {
                if param.optional && param.default_value.is_none() && !param.rest {
                    Type::Optional(Box::new(param.ty.clone()))
                } else {
                    param.ty.clone()
                }
            })
            .collect();
        let capture_names = closure_captures(params, body);
        let mut captures = capture_names
            .into_iter()
            .filter_map(|name| self.load_var(&name).map(|(slot, ty)| (name, slot, ty)))
            .collect::<Vec<_>>();
        // `closure_captures` returns a `HashSet`, whose order changes between
        // runs of the compiler, and this order is the field order of the
        // environment struct. Without the sort the same closure was laid out
        // differently from one compilation to the next. The async path below
        // already sorted; this one had been missed.
        captures.sort_by(|left, right| left.0.cmp(&right.0));

        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());

        // Build the closure environment. Two strategies depending on escape status:
        //
        // Escaping (stored in a variable, returned, etc.):
        //   - Heap-allocated struct whose fields hold copies of each captured value.
        //   - Caller is responsible for freeing the environment when the closure is
        //     dropped.  Non-Copy captures are moved; the outer binding is invalidated
        //     by the borrow checker.
        //
        // Non-escaping (direct argument to a synchronous array method):
        //   - Stack-allocated struct whose fields hold *pointers* to the outer slots.
        //   - No malloc/free; the environment is automatically reclaimed with the
        //     stack frame.  Captures are borrowed by reference and the outer binding
        //     remains valid after the call returns.
        // Destructor for the escaping environment, published to the binding that
        // owns the closure. Set inside the escaping branch, where the layout it
        // must match is known.
        let mut env_drop: Option<FunctionValue<'ctx>> = None;
        // Cleared rather than trusted: a stale `true` from an earlier closure
        // would suppress an ownership claim this one needs.
        self.closure_env_on_stack = false;
        let (environment_type, environment) = if captures.is_empty() {
            (self.context.struct_type(&[], false), pointer.const_null())
        } else if is_escaping {
            // Escaping heap layout: `{ i64 refcount, drop_fn, capture0, ... }`.
            // The count at slot 0 and the destructor at slot 1 are the header
            // the runtime's retain/release reads, so a closure aliased into
            // several owners shares one environment freed once. Captures start
            // at index 2; the three loops that walk them, this store, the
            // body's load, and the destructor, all add that offset.
            let i64_type = self.context.i64_type();
            let mut field_types = vec![i64_type.into(), pointer.into()];
            field_types.extend(captures.iter().map(|(_, _, ty)| self.llvm_type(ty)));
            let env_ty = self.context.struct_type(&field_types, false);

            // Built before the environment is filled so its pointer can be
            // stored into the header. `None` when no capture owns a clone: the
            // slot stays null and release just frees the struct.
            env_drop = self.emit_escaping_env_drop(&symbol, env_ty, &captures)?;

            let size = env_ty.size_of().unwrap();
            let (malloc, size) = self.declare_malloc(size);
            let env = self
                .builder
                .build_call(malloc, &[size.into()], "closure_environment")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_pointer_value();

            // The creating binding is the first owner, so the count starts at 1.
            let count_slot = self
                .builder
                .build_struct_gep(env_ty, env, 0, "closure_env_refcount")
                .unwrap();
            self.builder
                .build_store(count_slot, i64_type.const_int(1, false))
                .unwrap();
            let drop_slot = self
                .builder
                .build_struct_gep(env_ty, env, 1, "closure_env_drop")
                .unwrap();
            let drop_ptr = match env_drop {
                Some(drop) => drop.as_global_value().as_pointer_value(),
                None => pointer.const_null(),
            };
            self.builder.build_store(drop_slot, drop_ptr).unwrap();

            for (index, (_, slot, ty)) in captures.iter().enumerate() {
                let field = self
                    .builder
                    .build_struct_gep(env_ty, env, index as u32 + 2, "capture")
                    .unwrap();
                let value = self
                    .builder
                    .build_load(self.llvm_type(ty), *slot, "capture_value")
                    .unwrap();
                // A non-Copy capture is stored by *value*, which for a `string`
                // is the buffer pointer. Copying the pointer let the environment
                // outlive the buffer: the outer scope freed its own binding on
                // exit and the escaped closure was left reading freed memory.
                // Cloning gives the environment its own copy, released by the
                // destructor, so the two ownerships never overlap.
                if self.escaping_capture_is_owned(ty) {
                    self.emit_async_clone_value_into(field, value, ty)?;
                } else if self.capture_is_closure(ty) {
                    // A captured closure is stored by value, both share one
                    // environment, so the capture adds a reference the
                    // destructor releases. Without it, the captured closure was
                    // freed when the outer scope exited while this one still
                    // held it.
                    self.builder.build_store(field, value).unwrap();
                    self.emit_closure_retain(value);
                } else {
                    self.builder.build_store(field, value).unwrap();
                }
            }
            (env_ty, env)
        } else {
            // Non-escaping: one opaque pointer field per capture, pointing at the
            // outer alloca slot.  All fields have the same LLVM type (ptr) so the
            // struct layout is uniform regardless of the captured value types.
            let ptr_fields: Vec<inkwell::types::BasicTypeEnum<'ctx>> =
                captures.iter().map(|_| pointer.into()).collect();
            let env_ty = self.context.struct_type(&ptr_fields, false);
            let env = self
                .builder
                .build_alloca(env_ty, "closure_env_stack")
                .unwrap();
            self.closure_env_on_stack = true;
            for (index, (_, slot, _)) in captures.iter().enumerate() {
                let field = self
                    .builder
                    .build_struct_gep(env_ty, env, index as u32, "capture_ptr")
                    .unwrap();
                self.builder.build_store(field, *slot).unwrap();
            }
            (env_ty, env)
        };

        let fn_type = self.llvm_closure_fn_type(&param_types, ret_type);
        let fn_val = self.module.add_function(&symbol, fn_type, None);
        let entry = self.context.append_basic_block(fn_val, "entry");

        let outer_block = self.builder.get_insert_block();
        let outer_vars = std::mem::replace(&mut self.vars, vec![HashMap::new()]);
        let outer_owned_closures =
            std::mem::replace(&mut self.owned_closure_vars, vec![HashSet::new()]);
        let outer_owned_closure_drops =
            std::mem::replace(&mut self.owned_closure_drop_fns, vec![HashMap::new()]);
        let outer_owned_native =
            std::mem::replace(&mut self.owned_native_vars, vec![HashMap::new()]);
        let outer_native_results = std::mem::take(&mut self.pending_owned_native_results);
        // A `for...of` in the *caller* must not be released from inside this
        // body: its array is a value in another LLVM function, and emitting
        // that release here is a cross-function reference, invalid IR, the
        // same reason every stack above is swapped.
        let outer_for_of_iterables = std::mem::take(&mut self.for_of_iterable_cleanups);
        // A closure's own body needs its own conditionally-owned bookkeeping
        // exactly like every other scope-shaped field above it, without
        // this, a `.reduce()` callback compiled while the *outer* scope
        // already held a conditionally-owned binding (from an earlier
        // `.reduce()` call, say) pushed its own transient scope onto the
        // shared stack and never popped it back off before this function
        // returned, since nothing here ever restores it the way `vars` is
        // restored below. Two such calls in the same scope left
        // `conditionally_owned_vars` permanently one scope deeper than
        // `vars`, and the next scope-exit cleanup indexed into `vars` with
        // that stale, too-large scope index, caught as an index-out-of-
        // bounds panic before it could touch memory it does not own.
        let outer_conditionally_owned_vars =
            std::mem::replace(&mut self.conditionally_owned_vars, vec![HashMap::new()]);
        let outer_conditionally_owned_results =
            std::mem::take(&mut self.pending_conditionally_owned_results);
        // Same gap, same fix, for a `let`-declared `string` reassigned from
        // inside this closure's own body: its ownership bit lives in a scope
        // stack this function never resets either.
        let outer_mutable_string_ownership =
            std::mem::replace(&mut self.mutable_string_ownership, vec![HashMap::new()]);
        // And again for a `string[]` local's ownership mode. The closure body
        // resets `vars` to a stack of its own, so leaving the enclosing
        // function's mode stack in place left the two indexed by the same scope
        // number while describing different scopes, the cleanup then read
        // `vars[3]` out of a one-deep stack and panicked outright.
        let outer_string_array_ownership =
            std::mem::replace(&mut self.string_array_ownership, vec![HashMap::new()]);
        let outer_async_results = std::mem::take(&mut self.async_results);
        // A closure is a function of its own, so its `defer` registrations
        // belong to its own body and must not reach the enclosing one. Every
        // other per-function stack above is swapped for exactly this reason;
        // this one was missed, and the miss was invisible for as long as the
        // finalizers of an implicit exit were never emitted at all, the
        // registration landed in the caller's scope and then nobody ran it.
        // With that exit fixed, the caller started running the closure's
        // finalizers at the caller's own exit, which is how it surfaced.
        let outer_deferred_scopes = std::mem::replace(&mut self.deferred_scopes, vec![Vec::new()]);
        self.return_types.push(ret_type.clone());
        // A throw inside the closure is not caught by a `try` around it.
        self.push_throw_frame(Vec::new());
        self.builder.position_at_end(entry);

        let result: Result<(), String> = (|| {
            let env_param = fn_val.get_nth_param(0).unwrap().into_pointer_value();
            if is_escaping {
                // Escaping path: load each captured value from the env struct, copy
                // it into a fresh alloca so the closure body can mutate it locally
                // without aliasing the (already-freed, from the outer perspective)
                // original slot. Captures start at index 2, after the refcount
                // and destructor header.
                for (index, (name, _, ty)) in captures.iter().enumerate() {
                    let field = self
                        .builder
                        .build_struct_gep(environment_type, env_param, index as u32 + 2, name)
                        .unwrap();
                    let slot = self.builder.build_alloca(self.llvm_type(ty), name).unwrap();
                    let value = self
                        .builder
                        .build_load(self.llvm_type(ty), field, name)
                        .unwrap();
                    self.builder.build_store(slot, value).unwrap();
                    self.store_var(name, slot, ty.clone());
                }
            } else {
                // Non-escaping path: each env field is a pointer to the outer alloca.
                // Load the pointer and use it directly as the variable slot, reads
                // and writes go straight to the outer stack frame.
                for (index, (name, _, ty)) in captures.iter().enumerate() {
                    let field = self
                        .builder
                        .build_struct_gep(environment_type, env_param, index as u32, name)
                        .unwrap();
                    let outer_slot = self
                        .builder
                        .build_load(pointer, field, name)
                        .unwrap()
                        .into_pointer_value();
                    self.store_var(name, outer_slot, ty.clone());
                }
            }
            for (index, param) in params.iter().enumerate() {
                let storage_type = if param.optional && param.default_value.is_none() && !param.rest
                {
                    Type::Optional(Box::new(param.ty.clone()))
                } else {
                    param.ty.clone()
                };
                let param_idx = index as u32 + 1;
                match &param.pattern {
                    ParamPattern::Name(name) => {
                        let llvm_ty = self.llvm_type(&storage_type);
                        let alloca = self.builder.build_alloca(llvm_ty, name).unwrap();
                        let value = fn_val.get_nth_param(param_idx).unwrap();
                        self.builder.build_store(alloca, value).unwrap();
                        self.store_var(name, alloca, storage_type);
                    }
                    ParamPattern::Array(names) => {
                        let llvm_ty = self.llvm_type(&storage_type);
                        let alloca = self
                            .builder
                            .build_alloca(llvm_ty, "arrow_param_array")
                            .unwrap();
                        let value = fn_val.get_nth_param(param_idx).unwrap();
                        self.builder.build_store(alloca, value).unwrap();

                        let array_val = self
                            .builder
                            .build_load(llvm_ty, alloca, "arrow_param_array_loaded")
                            .map_err(|e| e.to_string())?
                            .into_struct_value();

                        let data = self
                            .builder
                            .build_extract_value(array_val, 0, "arrow_param_data")
                            .unwrap()
                            .into_pointer_value();
                        let length = self
                            .builder
                            .build_extract_value(array_val, 1, "arrow_param_len")
                            .unwrap()
                            .into_int_value();

                        let Type::Array(element) = &storage_type else {
                            return Err(
                                "error: arrow fn array destructure param must have array type"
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
                        let llvm_ty = self.llvm_type(&storage_type);
                        let alloca = self
                            .builder
                            .build_alloca(llvm_ty, "arrow_param_obj")
                            .unwrap();
                        let value = fn_val.get_nth_param(param_idx).unwrap();
                        self.builder.build_store(alloca, value).unwrap();

                        let struct_val = self
                            .builder
                            .build_load(llvm_ty, alloca, "arrow_param_obj_loaded")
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
                                    "error: arrow fn object destructure param must have a named or inline object type"
                                        .to_string(),
                                );
                            }
                        };
                        for binding_name in names {
                            let index = interface
                                .iter()
                                .position(|c| c.name == *binding_name)
                                .ok_or_else(|| {
                                    format!(
                                        "error: type `{type_name}` has no field `{binding_name}`"
                                    )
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

            // The body gets a scope of its own, above the one holding the
            // captures and parameters, for the same reason a named function
            // pushes one before its body: every cleanup walk stops at scope 1
            // when the function being emitted is not `main`, since scope 0 is
            // where the module globals live and only `main` may release those.
            // A closure left its locals in scope 0 and so released none of
            // them: `const held: string = "ab".toUpperCase();` inside an arrow
            // leaked its buffer on every call, while the same line in a named
            // function did not. The captures stay behind in scope 0, which is
            // right: the environment's destructor owns those, and releasing
            // them here as well would free them twice.
            self.push_scope();

            for stmt in body {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(stmt, fn_val)?;
            }

            if !self.current_block_terminated() {
                // Falling off the end of a closure is a normal scope exit and
                // runs its finalizers, the same as in a named function.
                self.emit_deferred_finalizers_in_current_scope(ScopeExitReason::Normal)?;
                self.emit_owned_closure_cleanups(None)?;
                if matches!(ret_type, Type::Void) {
                    self.builder.build_return(None).unwrap();
                } else {
                    self.builder.build_unreachable().unwrap();
                }
            }
            Ok(())
        })();

        self.deferred_scopes = outer_deferred_scopes;
        self.vars = outer_vars;
        self.owned_closure_vars = outer_owned_closures;
        self.owned_closure_drop_fns = outer_owned_closure_drops;
        self.owned_native_vars = outer_owned_native;
        self.pending_owned_native_results = outer_native_results;
        self.for_of_iterable_cleanups = outer_for_of_iterables;
        self.conditionally_owned_vars = outer_conditionally_owned_vars;
        self.pending_conditionally_owned_results = outer_conditionally_owned_results;
        self.mutable_string_ownership = outer_mutable_string_ownership;
        self.string_array_ownership = outer_string_array_ownership;
        self.async_results = outer_async_results;
        self.return_types.pop();
        self.pop_throw_frame();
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
            .build_insert_value(closure, environment, 1, "closure.env")
            .unwrap()
            .into_struct_value();
        // A synchronous closure carries its destructor in the environment
        // header and is released by reference count, so, unlike the async path,
        // it does not publish a pending drop. `env_drop` is already stored in
        // the header; binding it must not also route it through the direct-drop
        // path, which would free it once per owner.
        let _ = env_drop;
        Ok(closure.into())
    }

    /// Predicate shared by the clone into an escaping environment and the drop
    /// that releases it. They must agree exactly: cloning a field the drop does
    /// not release leaks it, and releasing a field the clone did not own frees
    /// borrowed memory, so both read this one function.
    fn escaping_capture_is_owned(&self, ty: &Type) -> bool {
        !ty.is_copy() && self.async_owned_value_supported(ty)
    }

    /// Whether a capture is itself a closure, stored by value so that both this
    /// environment and the outer scope reference one environment.
    fn capture_is_closure(&self, ty: &Type) -> bool {
        matches!(
            transparent_codegen_type(&self.resolve_type(ty)),
            Type::Function { .. }
        )
    }

    /// Builds the destructor for an escaping heap environment, or `None` when no
    /// capture needs releasing. Saves and restores the insertion point, so the
    /// caller stays positioned where it was.
    fn emit_escaping_env_drop(
        &mut self,
        symbol: &str,
        environment_type: inkwell::types::StructType<'ctx>,
        captures: &[(String, PointerValue<'ctx>, Type)],
    ) -> Result<Option<FunctionValue<'ctx>>, String> {
        if !captures
            .iter()
            .any(|(_, _, ty)| self.escaping_capture_is_owned(ty) || self.capture_is_closure(ty))
        {
            return Ok(None);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let restore = self.builder.get_insert_block();
        let drop = self.module.add_function(
            &format!("{symbol}_environment_drop"),
            self.context.void_type().fn_type(&[pointer.into()], false),
            None,
        );
        let entry = self.context.append_basic_block(drop, "entry");
        self.builder.position_at_end(entry);
        let environment = drop.get_first_param().unwrap().into_pointer_value();
        // Captures start at index 2, after the refcount and destructor header.
        for (index, (name, _, ty)) in captures.iter().enumerate() {
            let owned = self.escaping_capture_is_owned(ty);
            let closure = self.capture_is_closure(ty);
            if !owned && !closure {
                continue;
            }
            let field = self
                .builder
                .build_struct_gep(environment_type, environment, index as u32 + 2, name)
                .unwrap();
            if owned {
                self.emit_async_drop_value_in_place(drop, field, ty)?;
            } else {
                // A captured closure: release this environment's reference to it,
                // mirroring the retain taken when it was stored.
                let captured = self
                    .builder
                    .build_load(self.llvm_type(ty), field, name)
                    .unwrap();
                self.emit_closure_release(captured)?;
            }
        }
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[environment.into()], "")
            .unwrap();
        self.builder.build_return(None).unwrap();
        if let Some(block) = restore {
            self.builder.position_at_end(block);
        }
        Ok(Some(drop))
    }

    fn emit_async_arrow_fn(
        &mut self,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if params
            .iter()
            .any(|parameter| matches!(parameter.ty, Type::Infer))
            || matches!(ret_type, Type::Infer)
        {
            return Err(
                "error: async closure requires explicit parameter and return types during code generation"
                    .to_string(),
            );
        }
        let mut captures = closure_captures(params, body)
            .into_iter()
            .filter_map(|name| self.load_var(&name).map(|(slot, ty)| (name, slot, ty)))
            .collect::<Vec<_>>();
        captures.sort_by(|left, right| left.0.cmp(&right.0));
        let unsupported = captures
            .iter()
            .filter(|(_, _, ty)| !ty.is_copy() && !self.async_owned_value_supported(ty))
            .map(|(name, _, _)| name.as_str())
            .collect::<Vec<_>>();
        if !unsupported.is_empty() {
            return Err(format!(
                "error: async closure captures require a recursively owned representation; captured `{}`",
                unsupported.join("`, `")
            ));
        }
        let symbol = format!("__tyrus_async_arrow_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;
        let outer_block = self.builder.get_insert_block();
        let capture_params = captures.iter().map(|(name, _, ty)| Param {
            decorators: Vec::new(),
            pattern: ParamPattern::Name(name.clone()),
            ty: ty.clone(),
            mutable: false,
            optional: false,
            default_value: None,
            rest: false,
            span: tyrus_core::span::Span::DUMMY,
        });
        let all_params = capture_params
            .chain(params.iter().cloned())
            .collect::<Vec<_>>();
        self.forward_declare_fn(&symbol, &all_params, ret_type);
        // The closure body is a function of its own: it sees the captures as
        // parameters and nothing else. Leaving the enclosing scopes in place would
        // make the poll function emit cleanups for locals that live in the *caller's*
        // frame, which is a cross-function reference and invalid IR.
        let outer_vars = std::mem::replace(&mut self.vars, vec![HashMap::new()]);
        let outer_owned_closures =
            std::mem::replace(&mut self.owned_closure_vars, vec![HashSet::new()]);
        let outer_owned_closure_drops =
            std::mem::replace(&mut self.owned_closure_drop_fns, vec![HashMap::new()]);
        let outer_owned_native =
            std::mem::replace(&mut self.owned_native_vars, vec![HashMap::new()]);
        let outer_native_results = std::mem::take(&mut self.pending_owned_native_results);
        // A `for...of` in the *caller* must not be released from inside this
        // body: its array is a value in another LLVM function, and emitting
        // that release here is a cross-function reference, invalid IR, the
        // same reason every stack above is swapped.
        let outer_for_of_iterables = std::mem::take(&mut self.for_of_iterable_cleanups);
        let outer_conditionally_owned_vars =
            std::mem::replace(&mut self.conditionally_owned_vars, vec![HashMap::new()]);
        let outer_conditionally_owned_results =
            std::mem::take(&mut self.pending_conditionally_owned_results);
        let outer_mutable_string_ownership =
            std::mem::replace(&mut self.mutable_string_ownership, vec![HashMap::new()]);
        let outer_string_array_ownership =
            std::mem::replace(&mut self.string_array_ownership, vec![HashMap::new()]);
        // The captures lead `all_params`, and the environment owns them: its
        // drop function releases each one. Telling the frame how many leading
        // parameters are captures is what stops the frame's own drop from
        // releasing the same references a second time.
        let outer_capture_params =
            std::mem::replace(&mut self.async_capture_param_count, captures.len());
        let emitted = self.emit_async_function(&symbol, &all_params, ret_type, body);
        self.async_capture_param_count = outer_capture_params;
        self.vars = outer_vars;
        self.owned_closure_vars = outer_owned_closures;
        self.owned_closure_drop_fns = outer_owned_closure_drops;
        self.owned_native_vars = outer_owned_native;
        self.pending_owned_native_results = outer_native_results;
        self.for_of_iterable_cleanups = outer_for_of_iterables;
        self.conditionally_owned_vars = outer_conditionally_owned_vars;
        self.pending_conditionally_owned_results = outer_conditionally_owned_results;
        self.mutable_string_ownership = outer_mutable_string_ownership;
        self.string_array_ownership = outer_string_array_ownership;
        emitted?;
        if let Some(block) = outer_block {
            self.builder.position_at_end(block);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let environment_type = self.context.struct_type(
            &captures
                .iter()
                .map(|(_, _, ty)| self.llvm_type(ty))
                .collect::<Vec<_>>(),
            false,
        );
        let environment_drop = if captures.is_empty() {
            None
        } else {
            let drop = self.module.add_function(
                &format!("{symbol}_environment_drop"),
                self.context.void_type().fn_type(&[pointer.into()], false),
                None,
            );
            let entry = self.context.append_basic_block(drop, "entry");
            self.builder.position_at_end(entry);
            let environment = drop.get_first_param().unwrap().into_pointer_value();
            for (index, (_, _, ty)) in captures.iter().enumerate() {
                if ty.is_copy() {
                    continue;
                }
                let field = self
                    .builder
                    .build_struct_gep(
                        environment_type,
                        environment,
                        index as u32,
                        "async.closure.capture.drop",
                    )
                    .unwrap();
                self.emit_async_drop_value_in_place(drop, field, ty)?;
            }
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder
                .build_call(free, &[environment.into()], "")
                .unwrap();
            self.builder.build_return(None).unwrap();
            if let Some(block) = outer_block {
                self.builder.position_at_end(block);
            }
            Some(drop)
        };
        let environment = if captures.is_empty() {
            pointer.const_null()
        } else {
            let (malloc, size) = self.declare_malloc(environment_type.size_of().unwrap());
            let environment = self
                .builder
                .build_call(malloc, &[size.into()], "async.closure.environment")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_pointer_value();
            for (index, (_, slot, ty)) in captures.iter().enumerate() {
                let field = self
                    .builder
                    .build_struct_gep(
                        environment_type,
                        environment,
                        index as u32,
                        "async.closure.capture",
                    )
                    .unwrap();
                let value = self
                    .builder
                    .build_load(self.llvm_type(ty), *slot, "async.closure.capture.value")
                    .unwrap();
                if ty.is_copy() {
                    self.builder.build_store(field, value).unwrap();
                } else {
                    self.emit_async_clone_value_into(field, value, ty)?;
                }
            }
            environment
        };
        let param_types = params
            .iter()
            .map(|parameter| {
                if parameter.optional && parameter.default_value.is_none() && !parameter.rest {
                    Type::Optional(Box::new(parameter.ty.clone()))
                } else {
                    parameter.ty.clone()
                }
            })
            .collect::<Vec<_>>();
        let thunk = self.module.add_function(
            &format!("{symbol}_closure"),
            self.llvm_closure_fn_type(&param_types, ret_type),
            None,
        );
        let entry = self.context.append_basic_block(thunk, "entry");
        self.builder.position_at_end(entry);
        let env = thunk.get_first_param().unwrap().into_pointer_value();
        let mut arguments: Vec<BasicMetadataValueEnum<'ctx>> = Vec::with_capacity(all_params.len());
        for (index, (_, _, ty)) in captures.iter().enumerate() {
            let field = self
                .builder
                .build_struct_gep(environment_type, env, index as u32, "async.closure.capture")
                .unwrap();
            arguments.push(
                self.builder
                    .build_load(self.llvm_type(ty), field, "async.closure.capture.value")
                    .unwrap()
                    .into(),
            );
        }
        arguments.extend((0..params.len()).map(|index| {
            BasicMetadataValueEnum::from(thunk.get_nth_param(index as u32 + 1).unwrap())
        }));
        let function = *self
            .fns
            .get(&symbol)
            .ok_or_else(|| "internal: async closure wrapper was not registered".to_string())?;
        let promise = self
            .builder
            .build_call(function, &arguments, "async.closure.call")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| "internal: async closure wrapper lost its Promise".to_string())?;
        self.builder.build_return(Some(&promise)).unwrap();
        if let Some(block) = outer_block {
            self.builder.position_at_end(block);
        }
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
                thunk.as_global_value().as_pointer_value(),
                0,
                "async.closure.function",
            )
            .unwrap()
            .into_struct_value();
        closure = self
            .builder
            .build_insert_value(closure, environment, 1, "async.closure.env")
            .unwrap()
            .into_struct_value();
        self.pending_closure_drop_fn = environment_drop;
        Ok(closure.into())
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "the arguments mirror contextual arrow metadata and borrowed slices avoid cloning"
    )]
    pub(super) fn emit_contextual_arrow_fn(
        &mut self,
        params: &[Param],
        declared_return: &Type,
        body: &[Stmt],
        expected_params: &[Type],
        expected_return: &Type,
        is_async: bool,
        is_escaping: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let params = params
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let mut parameter = parameter.clone();
                let param_name = parameter
                    .pattern
                    .binding_names()
                    .first()
                    .copied()
                    .unwrap_or("param")
                    .to_string();
                if matches!(parameter.ty, Type::Infer) {
                    parameter.ty = expected_params.get(index).cloned().ok_or_else(|| {
                        format!("error: cannot infer type of callback parameter `{param_name}`",)
                    })?;
                }
                Ok(parameter)
            })
            .collect::<Result<Vec<_>, String>>()?;
        let return_type = if matches!(declared_return, Type::Infer) {
            expected_return.clone()
        } else {
            declared_return.clone()
        };
        if matches!(return_type, Type::Infer) {
            return Err(
                "error: cannot infer callback return type during code generation".to_string(),
            );
        }
        if is_async {
            self.emit_async_arrow_fn(&params, &return_type, body)
        } else {
            self.emit_arrow_fn(&params, &return_type, body, is_escaping)
        }
    }

    pub(super) fn emit_closure_call(
        &mut self,
        closure: BasicValueEnum<'ctx>,
        params: &[Type],
        ret: &Type,
        args: &[BasicValueEnum<'ctx>],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        let closure = closure.into_struct_value();
        let function = self
            .builder
            .build_extract_value(closure, 0, "callback_function")
            .unwrap()
            .into_pointer_value();
        let environment = self
            .builder
            .build_extract_value(closure, 1, "callback_environment")
            .unwrap();
        let mut call_args = vec![environment.into()];
        call_args.extend(args.iter().copied().map(BasicMetadataValueEnum::from));
        let call = self
            .builder
            .build_indirect_call(
                self.llvm_closure_fn_type(params, ret),
                function,
                &call_args,
                "callback_call",
            )
            .unwrap();
        Ok(call.try_as_basic_value().basic())
    }

    pub(super) fn release_synchronous_closure(
        &self,
        closure: BasicValueEnum<'ctx>,
        owned: bool,
    ) -> Result<(), String> {
        if !owned {
            return Ok(());
        }
        let environment = self
            .builder
            .build_extract_value(
                closure.into_struct_value(),
                1,
                "callback_environment_release",
            )
            .unwrap()
            .into_pointer_value();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[environment.into()], "")
            .unwrap();
        Ok(())
    }

    pub(super) fn emit_expr_for_side_effects(
        &mut self,
        expr: &Expr,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        match expr.kind() {
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => self.emit_if_stmt(cond, then_block, else_block.as_deref(), fn_val),
            // A logical expression statement (`cond && effect();`) short-circuits
            // for effect, so the right side is emitted without producing a value.
            ExprKind::BinOp {
                op: op @ (BinOp::And | BinOp::Or),
                left,
                right,
            } => self.emit_logical_side_effect(op, left, right, fn_val),
            _ => {
                // A bare statement whose expression produces a fresh closure
                // reference (a call returning a closure, or an arrow function
                // literal) and never binds it, `buildGreeter("TitenQ");`, the
                // returned greeter discarded outright, held the one reference
                // its construction handed over with nobody to release it,
                // leaking the whole environment. `VarDecl` already retains or
                // skips a retain for this exact set of "fresh" shapes when
                // binding a closure to a name; discarding it here needs the
                // opposite: release the reference immediately, since nothing
                // else will ever own it.
                if let Some(ty) = self.expr_type_hint(expr).map(|ty| self.resolve_type(&ty)) {
                    if matches!(transparent_codegen_type(&ty), Type::Function { .. })
                        && matches!(
                            expr.kind(),
                            ExprKind::FnCall { .. }
                                | ExprKind::MethodCall { .. }
                                | ExprKind::CallValue { .. }
                                | ExprKind::ArrowFn { .. }
                        )
                    {
                        let value = self.emit_expr(expr)?;
                        self.emit_closure_release(value)?;
                        return Ok(());
                    }
                }
                let value = self.emit_expr(expr)?;
                if !self.async_results.is_empty() {
                    if let Some(ty) = self.expr_type_hint(expr).map(|ty| self.resolve_type(&ty)) {
                        self.emit_async_cleanup_source_expression(value, &ty, expr)?;
                    }
                }
                Ok(())
            }
        }
    }

    fn emit_logical_side_effect(
        &mut self,
        op: &BinOp,
        left: &Expr,
        right: &Expr,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let left_value = self.emit_condition_value(left)?;
        let right_block = self
            .context
            .append_basic_block(fn_val, "logical.stmt.right");
        let merge_block = self
            .context
            .append_basic_block(fn_val, "logical.stmt.merge");
        match op {
            BinOp::And => self
                .builder
                .build_conditional_branch(left_value, right_block, merge_block)
                .unwrap(),
            BinOp::Or => self
                .builder
                .build_conditional_branch(left_value, merge_block, right_block)
                .unwrap(),
            _ => unreachable!(),
        };
        self.builder.position_at_end(right_block);
        // `&&` narrows an optional left to its present type in the right side.
        self.push_scope();
        if matches!(op, BinOp::And) {
            if let Some(name) = Self::detect_optional_presence_narrowing(left) {
                if let Some(concrete) = self.optional_present_type(&name) {
                    self.store_concrete_type(&name, concrete);
                }
            }
        }
        self.emit_expr_for_side_effects(right, fn_val)?;
        self.pop_scope();
        if !self.current_block_terminated() {
            self.builder
                .build_unconditional_branch(merge_block)
                .unwrap();
        }
        self.builder.position_at_end(merge_block);
        Ok(())
    }

    // ── Binary operations ─────────────────────────────────────────────────────

    /// The operands of a string concatenation chain, left to right, or `None`
    /// when this is not one.
    ///
    /// `a + b + c` parses as `(a + b) + c`, so the chain is found by walking
    /// the left spine. Every operand has to be a string for the flattening to
    /// apply: a chain is only a chain if no operator along it does something
    /// other than concatenate.
    fn collect_string_concat_chain<'e>(
        &mut self,
        left: &'e Expr,
        right: &'e Expr,
    ) -> Option<Vec<&'e Expr>> {
        let mut parts = vec![right];
        let mut node = left;
        loop {
            match node.kind() {
                ExprKind::BinOp {
                    op: BinOp::Add,
                    left: inner_left,
                    right: inner_right,
                } => {
                    parts.push(inner_right);
                    node = inner_left;
                }
                _ => {
                    parts.push(node);
                    break;
                }
            }
        }
        // Fewer than three operands is what `emit_string_concat` already does
        // in one allocation, so there is nothing to flatten.
        if parts.len() < 3 {
            return None;
        }
        parts.reverse();
        if parts
            .iter()
            .all(|part| matches!(self.expr_type_hint(part), Some(Type::Str)))
        {
            Some(parts)
        } else {
            None
        }
    }

    /// Emits a flattened concatenation chain.
    ///
    /// The operands are emitted in source order, which is what keeps their side
    /// effects in the order the pairwise form produced them, the flattening
    /// changes how many buffers are allocated, never when anything runs.
    fn emit_string_concat_chain(
        &mut self,
        parts: &[&Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let mut values = Vec::with_capacity(parts.len());
        for part in parts {
            values.push(self.emit_expr_as(part, &Type::Str)?);
        }
        let structs = values
            .iter()
            .map(|value| value.into_struct_value())
            .collect::<Vec<_>>();
        let concatenated = self.emit_string_concat_many(&structs)?;
        if !self.async_results.is_empty() {
            for (value, part) in values.iter().zip(parts) {
                self.emit_async_cleanup_source_expression(*value, &Type::Str, part)?;
            }
        }
        // A fresh buffer that nothing else claims yet, exactly as the pairwise
        // form produced, the intermediates it used to leave behind are the
        // only thing that changed.
        self.record_owned_native_result(concatenated, Type::Str);
        Ok(concatenated)
    }

    pub(super) fn emit_binop(
        &mut self,
        op: &BinOp,
        left: &Expr,
        right: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if matches!(op, BinOp::And | BinOp::Or) {
            return self.emit_short_circuit_boolean(op, left, right);
        }
        if matches!(op, BinOp::NullCoalesce) {
            return self.emit_null_coalesce(left, right);
        }
        if matches!(op, BinOp::Add) {
            if let Some(parts) = self.collect_string_concat_chain(left, right) {
                return self.emit_string_concat_chain(&parts);
            }
        }

        let hint = self
            .expr_type_hint(left)
            .or_else(|| self.expr_type_hint(right));
        if matches!(
            hint.as_ref().map(transparent_codegen_type),
            Some(Type::Decimal)
        ) && matches!(
            op,
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Pow
        ) {
            return self.emit_decimal_arithmetic(op, left, right);
        }
        if matches!(
            hint.as_ref().map(transparent_codegen_type),
            Some(Type::Decimal)
        ) && matches!(
            op,
            BinOp::Eq | BinOp::Neq | BinOp::Gt | BinOp::Lt | BinOp::Gte | BinOp::Lte
        ) {
            return self.emit_decimal_comparison(op, left, right);
        }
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

        // Determine if unsigned for integer operations
        let is_unsigned = hint.as_ref().map(is_unsigned_int_type).unwrap_or(false);

        match op {
            BinOp::Add => {
                if lv.is_struct_value() && rv.is_struct_value() {
                    let concatenated =
                        self.emit_string_concat(lv.into_struct_value(), rv.into_struct_value())?;
                    if !self.async_results.is_empty() {
                        self.emit_async_cleanup_source_expression(lv, &Type::Str, left)?;
                        self.emit_async_cleanup_source_expression(rv, &Type::Str, right)?;
                    }
                    // `emit_string_concat` always builds a fresh buffer,
                    // unlike a value that might alias its operand, `a + b`
                    // never returns either operand's own pointer, so this is
                    // unconditionally an allocation nothing else claims yet.
                    self.record_owned_native_result(concatenated, Type::Str);
                    Ok(concatenated)
                } else if lv.is_pointer_value() || rv.is_pointer_value() {
                    Err("error: string concatenation requires two string operands".to_string())
                } else if lv.is_int_value() && rv.is_int_value() {
                    let a = lv.into_int_value();
                    let b = rv.into_int_value();
                    let r = self.builder.build_int_add(a, b, "add").unwrap();
                    if !is_unsigned {
                        self.emit_signed_overflow_check(a, b, r, true, "+");
                    }
                    Ok(r.into())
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
                    let a = lv.into_int_value();
                    let b = rv.into_int_value();
                    let r = self.builder.build_int_sub(a, b, "sub").unwrap();
                    if !is_unsigned {
                        self.emit_signed_overflow_check(a, b, r, false, "-");
                    }
                    Ok(r.into())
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
                    let divisor = rv.into_int_value();
                    if !self.expr_is_known_non_zero(right) {
                        let message = "tyrus runtime error: integer division by zero".to_string();
                        self.emit_zero_check(divisor, &message);
                    }
                    if is_unsigned {
                        Ok(self
                            .builder
                            .build_int_unsigned_div(lv.into_int_value(), divisor, "udiv")
                            .unwrap()
                            .into())
                    } else {
                        Ok(self
                            .builder
                            .build_int_signed_div(lv.into_int_value(), divisor, "div")
                            .unwrap()
                            .into())
                    }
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
                    let divisor = rv.into_int_value();
                    if !self.expr_is_known_non_zero(right) {
                        let message = "tyrus runtime error: integer remainder by zero".to_string();
                        self.emit_zero_check(divisor, &message);
                    }
                    if is_unsigned {
                        Ok(self
                            .builder
                            .build_int_unsigned_rem(lv.into_int_value(), divisor, "uremainder")
                            .unwrap()
                            .into())
                    } else {
                        Ok(self
                            .builder
                            .build_int_signed_rem(lv.into_int_value(), divisor, "remainder")
                            .unwrap()
                            .into())
                    }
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
            BinOp::Eq => self.emit_value_equality(lv, rv, left, right),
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
                } else if self.is_string_value(lv) && self.is_string_value(rv) {
                    self.emit_string_equality(lv.into_struct_value(), rv.into_struct_value(), false)
                } else if (lv.is_pointer_value() || self.is_string_value(lv))
                    && (rv.is_pointer_value() || self.is_string_value(rv))
                {
                    let operand = if matches!(right.kind(), ExprKind::Null) {
                        lv
                    } else if matches!(left.kind(), ExprKind::Null) {
                        rv
                    } else {
                        return Err("error: pointer inequality is only supported against `null`"
                            .to_string());
                    };
                    let is_null = if self.is_string_value(operand) {
                        self.string_is_null(operand.into_struct_value())?
                    } else {
                        self.builder
                            .build_is_null(operand.into_pointer_value(), "is_null")
                            .unwrap()
                    };
                    Ok(self
                        .builder
                        .build_not(is_null, "is_not_null")
                        .unwrap()
                        .into())
                } else {
                    // Unordered, not ordered: `!==` is the negation of `===`,
                    // and `===` is `OEQ`, which is false when either side is
                    // NaN. Its negation must therefore be true there, which is
                    // `UNE`. `ONE` is false for NaN as well, so with it both
                    // `NaN === NaN` and `NaN !== NaN` answered `false` and a
                    // program had no operator that could tell a NaN apart.
                    Ok(self
                        .builder
                        .build_float_compare(
                            inkwell::FloatPredicate::UNE,
                            lv.into_float_value(),
                            rv.into_float_value(),
                            "fneq",
                        )
                        .unwrap()
                        .into())
                }
            }
            BinOp::Gt => {
                let (int_pred, float_pred) = if is_unsigned {
                    (IntPredicate::UGT, inkwell::FloatPredicate::OGT)
                } else {
                    (IntPredicate::SGT, inkwell::FloatPredicate::OGT)
                };
                self.emit_comparison(lv, rv, int_pred, float_pred, "gt")
            }
            BinOp::Lt => {
                let (int_pred, float_pred) = if is_unsigned {
                    (IntPredicate::ULT, inkwell::FloatPredicate::OLT)
                } else {
                    (IntPredicate::SLT, inkwell::FloatPredicate::OLT)
                };
                self.emit_comparison(lv, rv, int_pred, float_pred, "lt")
            }
            BinOp::Gte => {
                let (int_pred, float_pred) = if is_unsigned {
                    (IntPredicate::UGE, inkwell::FloatPredicate::OGE)
                } else {
                    (IntPredicate::SGE, inkwell::FloatPredicate::OGE)
                };
                self.emit_comparison(lv, rv, int_pred, float_pred, "gte")
            }
            BinOp::Lte => {
                let (int_pred, float_pred) = if is_unsigned {
                    (IntPredicate::ULE, inkwell::FloatPredicate::OLE)
                } else {
                    (IntPredicate::SLE, inkwell::FloatPredicate::OLE)
                };
                self.emit_comparison(lv, rv, int_pred, float_pred, "lte")
            }
            BinOp::BitAnd => {
                if lv.is_int_value() && rv.is_int_value() {
                    Ok(self
                        .builder
                        .build_and(lv.into_int_value(), rv.into_int_value(), "bitand")
                        .unwrap()
                        .into())
                } else {
                    Err("error: `&` requires integer operands".to_string())
                }
            }
            BinOp::BitOr => {
                if lv.is_int_value() && rv.is_int_value() {
                    Ok(self
                        .builder
                        .build_or(lv.into_int_value(), rv.into_int_value(), "bitor")
                        .unwrap()
                        .into())
                } else {
                    Err("error: `|` requires integer operands".to_string())
                }
            }
            BinOp::BitXor => {
                if lv.is_int_value() && rv.is_int_value() {
                    Ok(self
                        .builder
                        .build_xor(lv.into_int_value(), rv.into_int_value(), "bitxor")
                        .unwrap()
                        .into())
                } else {
                    Err("error: `^` requires integer operands".to_string())
                }
            }
            BinOp::Shl => {
                if lv.is_int_value() && rv.is_int_value() {
                    Ok(self
                        .builder
                        .build_left_shift(lv.into_int_value(), rv.into_int_value(), "shl")
                        .unwrap()
                        .into())
                } else {
                    Err("error: `<<` requires integer operands".to_string())
                }
            }
            BinOp::Shr => {
                if lv.is_int_value() && rv.is_int_value() {
                    // Signed → arithmetic shift, unsigned → logical shift
                    let arithmetic = !is_unsigned;
                    Ok(self
                        .builder
                        .build_right_shift(
                            lv.into_int_value(),
                            rv.into_int_value(),
                            arithmetic,
                            "shr",
                        )
                        .unwrap()
                        .into())
                } else {
                    Err("error: `>>` requires integer operands".to_string())
                }
            }
            BinOp::UShr => {
                if lv.is_int_value() && rv.is_int_value() {
                    Ok(self
                        .builder
                        .build_right_shift(lv.into_int_value(), rv.into_int_value(), false, "ushr")
                        .unwrap()
                        .into())
                } else {
                    Err("error: `>>>` requires integer operands".to_string())
                }
            }
            BinOp::And | BinOp::Or | BinOp::NullCoalesce => {
                unreachable!("lazy operators are emitted before eager operands")
            }
        }
    }

    fn emit_decimal_arithmetic(
        &mut self,
        op: &BinOp,
        left: &Expr,
        right: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let decimal = self.llvm_type(&Type::Decimal);
        if let Some(value) = codegen_constant_decimal(&Expr::synthetic(ExprKind::BinOp {
            op: op.clone(),
            left: Box::new(left.clone()),
            right: Box::new(right.clone()),
        })) {
            let value = value?;
            return Ok(decimal
                .into_struct_type()
                .const_named_struct(&[
                    self.const_i128_value(value.coefficient).into(),
                    self.context
                        .i32_type()
                        .const_int(value.exponent as u64, true)
                        .into(),
                ])
                .into());
        }
        let left_value = self.emit_expr_as(left, &Type::Decimal)?;
        let right_value = self.emit_expr_as(right, &Type::Decimal)?;
        let left_slot = self.builder.build_alloca(decimal, "decimal.left").unwrap();
        let right_slot = self.builder.build_alloca(decimal, "decimal.right").unwrap();
        let result_slot = self
            .builder
            .build_alloca(decimal, "decimal.result")
            .unwrap();
        self.builder.build_store(left_slot, left_value).unwrap();
        self.builder.build_store(right_slot, right_value).unwrap();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            match op {
                BinOp::Add => "tyrus_decimal_add",
                BinOp::Sub => "tyrus_decimal_sub",
                BinOp::Mul => "tyrus_decimal_mul",
                BinOp::Div => "tyrus_decimal_div",
                BinOp::Pow => "tyrus_decimal_pow",
                _ => unreachable!("decimal arithmetic codegen received a different operator"),
            },
            &[pointer.into(), pointer.into(), pointer.into()],
            None,
        );
        self.builder
            .build_call(
                function,
                &[result_slot.into(), left_slot.into(), right_slot.into()],
                "",
            )
            .unwrap();
        Ok(self
            .builder
            .build_load(decimal, result_slot, "decimal.value")
            .unwrap())
    }

    fn emit_decimal_comparison(
        &mut self,
        op: &BinOp,
        left: &Expr,
        right: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if let (Some(left), Some(right)) = (
            codegen_constant_decimal(left),
            codegen_constant_decimal(right),
        ) {
            let ordering = left?
                .compare(right?)
                .map_err(|error| format!("decimal constant evaluation failed: {error:?}"))?;
            let result = match op {
                BinOp::Eq => ordering.is_eq(),
                BinOp::Neq => !ordering.is_eq(),
                BinOp::Gt => ordering.is_gt(),
                BinOp::Lt => ordering.is_lt(),
                BinOp::Gte => !ordering.is_lt(),
                BinOp::Lte => !ordering.is_gt(),
                _ => unreachable!("decimal comparison codegen received a different operator"),
            };
            return Ok(self
                .context
                .bool_type()
                .const_int(u64::from(result), false)
                .into());
        }
        let decimal = self.llvm_type(&Type::Decimal);
        let left_value = self.emit_expr_as(left, &Type::Decimal)?;
        let right_value = self.emit_expr_as(right, &Type::Decimal)?;
        let left_slot = self
            .builder
            .build_alloca(decimal, "decimal.compare.left")
            .unwrap();
        let right_slot = self
            .builder
            .build_alloca(decimal, "decimal.compare.right")
            .unwrap();
        self.builder.build_store(left_slot, left_value).unwrap();
        self.builder.build_store(right_slot, right_value).unwrap();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let compare = self.declare_libc_fn(
            "tyrus_decimal_compare",
            &[pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let result = self
            .builder
            .build_call(
                compare,
                &[left_slot.into(), right_slot.into()],
                "decimal.compare",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let predicate = match op {
            BinOp::Eq => IntPredicate::EQ,
            BinOp::Neq => IntPredicate::NE,
            BinOp::Gt => IntPredicate::SGT,
            BinOp::Lt => IntPredicate::SLT,
            BinOp::Gte => IntPredicate::SGE,
            BinOp::Lte => IntPredicate::SLE,
            _ => unreachable!("decimal comparison codegen received a different operator"),
        };
        Ok(self
            .builder
            .build_int_compare(
                predicate,
                result,
                self.context.i32_type().const_zero(),
                "decimal.comparison",
            )
            .unwrap()
            .into())
    }

    fn emit_short_circuit_boolean(
        &mut self,
        op: &BinOp,
        left: &Expr,
        right: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let left_value = self.emit_condition_value(left)?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: logical expression outside function")?;
        let right_block = self.context.append_basic_block(function, "logical.right");
        let merge_block = self.context.append_basic_block(function, "logical.merge");
        let left_block = self.builder.get_insert_block().unwrap();

        match op {
            BinOp::And => self
                .builder
                .build_conditional_branch(left_value, right_block, merge_block)
                .unwrap(),
            BinOp::Or => self
                .builder
                .build_conditional_branch(left_value, merge_block, right_block)
                .unwrap(),
            _ => unreachable!(),
        };

        self.builder.position_at_end(right_block);
        // `&&` evaluates the right operand only when the left is truthy, so an
        // optional left narrows to its present type in the right operand.
        self.push_scope();
        if matches!(op, BinOp::And) {
            if let Some(name) = Self::detect_optional_presence_narrowing(left) {
                if let Some(concrete) = self.optional_present_type(&name) {
                    self.store_concrete_type(&name, concrete);
                }
            }
        }
        let right_value = self.emit_condition_value(right)?;
        self.pop_scope();
        self.builder
            .build_unconditional_branch(merge_block)
            .unwrap();
        let evaluated_right_block = self.builder.get_insert_block().unwrap();

        self.builder.position_at_end(merge_block);
        let phi = self
            .builder
            .build_phi(self.context.bool_type(), "logical")
            .unwrap();
        phi.add_incoming(&[
            (&left_value, left_block),
            (&right_value, evaluated_right_block),
        ]);
        Ok(phi.as_basic_value())
    }

    /// `response.header(name)` on either HTTP client response, whose box is a
    /// `string?` the runtime built with a fresh `alloc_string` for a header it
    /// found and a null pointer for one it did not.
    ///
    /// It belongs with the other provably owned shapes in `??`: the payload is
    /// never a static or borrowed string, so discarding the box's original
    /// after the merged result has cloned it is a release and not corruption.
    /// Without it, `response.header("location") ?? "missing"` leaked the
    /// header's text once per read.
    fn http_response_header_call(&mut self, expr: &Expr) -> bool {
        let ExprKind::MethodCall { object, method, .. } = expr.kind() else {
            return false;
        };
        if method != "header" {
            return false;
        }
        matches!(
            self.expr_type_hint(object),
            Some(Type::Named(ref name))
                if name == "HttpClientResponse" || name == "HttpClientStreamResponse"
        )
    }

    fn emit_null_coalesce(
        &mut self,
        left: &Expr,
        right: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let Type::Optional(inner) = self
            .expr_type_hint(left)
            .ok_or("error: cannot infer nullish operand type")?
        else {
            return Err("error: left operand of `??` must be optional".to_string());
        };
        let inner = self.resolve_type(&inner);
        let owned_result = !inner.is_copy() && self.async_owned_value_supported(&inner);
        // Whether the box's payload is *provably* an allocation, as opposed to
        // merely being a non-`Copy` type. `owned_result` alone is not enough: an
        // `OptionalFieldAccess` box holds whatever the field currently has,
        // which can be a static string a struct literal was built with, and
        // freeing that is corruption, not a leak, confirmed with a segfault
        // before this was narrowed. An `OptionalMethodCall` is different: every
        // string-returning method reachable through `?.` genuinely allocates,
        // matching the same reasoning `async_owned_string_expression` already
        // relies on elsewhere. So does a direct call to one of the handful of
        // native builtins that return `Optional<Str>` already boxed on the
        // runtime side (`box_optional_pointer` in `os.rs`/`fs.rs`), `mime`,
        // `clipboardRead`, `desktopDir`, `documentsDir`, `whoami`, every
        // present payload there is a fresh `alloc_string`/native allocation,
        // never a borrowed or static string, matching `OptionalMethodCall`'s
        // guarantee exactly. A `left` that is none of these, an `Ident`
        // referring to an optional bound earlier, say, is conservatively left
        // alone too: its provenance is not visible here.
        let present_payload_is_provably_owned = owned_result
            && (matches!(left.kind(), ExprKind::OptionalMethodCall { .. })
                || self.async_owned_array_removal(left)
                || self.http_response_header_call(left)
                || matches!(
                    left.kind(),
                    ExprKind::FnCall { callee, .. }
                        if matches!(
                            callee.as_str(),
                            "__tyrus_fs_mime"
                                | "__tyrus_os_desktopDir"
                                | "__tyrus_os_documentsDir"
                                | "__tyrus_os_whoami"
                                | "__tyrus_os_clipboardRead"
                        )
                ));
        let left_value = self.emit_expr(left)?;
        let left_pointer = left_value.into_pointer_value();
        // Whether `left` evaluated to a box this expression is the sole,
        // brand-new owner of, an `OptionalMethodCall` or `OptionalFieldAccess`
        // result, never a bound variable merely being read. `forget` both
        // detects this (only a fresh registration matches by SSA identity) and
        // detaches it, so neither `discard_owned_native_result` nor a binding's
        // `nested_owned` check can also try to release it later: this
        // expression is about to be its one and only release, once, right
        // below, not by whatever plan it carries (that plan is for a box that
        // *becomes* a binding, i.e. never reaches `??` at all), but by a flat
        // free of the header, since the payload is handled separately, per
        // branch, immediately below.
        let async_fresh_box = if self.async_results.is_empty() {
            false
        } else {
            match left.kind() {
                ExprKind::OptionalMethodCall { .. } => true,
                ExprKind::OptionalFieldAccess { object, field } => {
                    let receiver = match self.expr_type_hint(object) {
                        Some(Type::Optional(receiver)) => Some(receiver),
                        _ => None,
                    };
                    receiver
                        .and_then(|receiver| self.field_type_on(&receiver, field))
                        .is_some_and(|field_type| {
                            !matches!(transparent_codegen_type(&field_type), Type::Optional(_))
                        })
                }
                _ => self.async_owned_array_removal(left),
            }
        };
        let owns_left_box = self.forget_owned_native_result(left_value) || async_fresh_box;
        let is_null = self.builder.build_is_null(left_pointer, "is_null").unwrap();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: nullish expression outside function")?;
        let fallback = self
            .context
            .append_basic_block(function, "coalesce.fallback");
        let present = self
            .context
            .append_basic_block(function, "coalesce.present");
        let merge = self.context.append_basic_block(function, "coalesce.merge");
        self.builder
            .build_conditional_branch(is_null, fallback, present)
            .unwrap();

        self.builder.position_at_end(fallback);
        // `left_pointer` is null on this path (it is why we are here), so
        // freeing it is a no-op, included for the same reason the present
        // branch's free is not conditional on presence: the box's lifetime
        // ends with this expression either way.
        if owns_left_box {
            self.emit_pointer_free(left_pointer);
        }
        let fallback_source = self.emit_expr_as(right, &inner)?;
        let fallback_value = if owned_result {
            let slot = self
                .entry_alloca(self.llvm_type(&inner), "coalesce.fallback.owned")
                .expect("a stack slot needs an enclosing function");
            self.emit_async_clone_value_into(slot, fallback_source, &inner)?;
            self.emit_async_cleanup_source_expression(fallback_source, &inner, right)?;
            self.builder
                .build_load(self.llvm_type(&inner), slot, "coalesce.fallback.value")
                .unwrap()
        } else {
            fallback_source
        };
        self.builder.build_unconditional_branch(merge).unwrap();
        let fallback_block = self.builder.get_insert_block().unwrap();

        self.builder.position_at_end(present);
        let present_source = self
            .builder
            .build_load(self.llvm_type(&inner), left_pointer, "optional_value")
            .unwrap();
        // The payload is out; the box's own header can go now. Distinct from
        // `present_source` (the payload), this frees `left_pointer` itself,
        // the block the box occupied, never touched by the discard below.
        if owns_left_box {
            self.emit_pointer_free(left_pointer);
        }
        let present_value = if owned_result {
            let slot = self
                .entry_alloca(self.llvm_type(&inner), "coalesce.present.owned")
                .expect("a stack slot needs an enclosing function");
            self.emit_async_clone_value_into(slot, present_source, &inner)?;
            if present_payload_is_provably_owned {
                // The clone gives the merged result its own copy, so the box's
                // original payload is now unclaimed: nothing else will ever
                // read it, and the box's own release only frees its header,
                // never recursing into what it held (`ReleasePlan::Value`).
                // Discarding it here, matching the fallback branch below,
                // which already releases its own source after cloning,
                // closes exactly that gap, for the one shape it is provable.
                let discard_slot = self
                    .entry_alloca(self.llvm_type(&inner), "coalesce.present.discard")
                    .expect("a stack slot needs an enclosing function");
                self.builder
                    .build_store(discard_slot, present_source)
                    .unwrap();
                self.emit_async_drop_value_in_place(function, discard_slot, &inner)?;
            }
            self.builder
                .build_load(self.llvm_type(&inner), slot, "coalesce.present.value")
                .unwrap()
        } else {
            present_source
        };
        self.builder.build_unconditional_branch(merge).unwrap();
        let present_block = self.builder.get_insert_block().unwrap();

        self.builder.position_at_end(merge);
        let phi = self
            .builder
            .build_phi(self.llvm_type(&inner), "coalesce")
            .unwrap();
        phi.add_incoming(&[
            (&fallback_value, fallback_block),
            (&present_value, present_block),
        ]);
        let value = phi.as_basic_value();
        if owned_result {
            self.record_owned_native_result(value, inner);
        }
        Ok(value)
    }

    /// `==` on two already-emitted values: shared by `emit_binop` (`a == b`)
    /// and `emit_chained_comparison` (`a == b == c`, comparing an
    /// already-cached term against the next one). `left_expr`/`right_expr`
    /// are the source expressions the values came from, needed only to tell
    /// a string comparison and a `null` check apart from a plain pointer
    /// compare -- the same distinction `emit_binop`'s own `Eq` arm always
    /// made before this was factored out.
    pub(super) fn emit_value_equality(
        &mut self,
        lv: BasicValueEnum<'ctx>,
        rv: BasicValueEnum<'ctx>,
        left_expr: &Expr,
        right_expr: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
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
        } else if self.is_string_value(lv) && self.is_string_value(rv) {
            // Two strings compare by content. The shape decides it, so this no
            // longer depends on both sides carrying a `Type::Str` hint.
            self.emit_string_equality(lv.into_struct_value(), rv.into_struct_value(), true)
        } else if (lv.is_pointer_value() || self.is_string_value(lv))
            && (rv.is_pointer_value() || self.is_string_value(rv))
        {
            let operand = if matches!(right_expr.kind(), ExprKind::Null) {
                lv
            } else if matches!(left_expr.kind(), ExprKind::Null) {
                rv
            } else {
                return Err("error: pointer equality is only supported against `null`".to_string());
            };
            // A string is a value, so its emptiness is read from the pointer
            // it carries rather than from the value itself.
            let is_null = if self.is_string_value(operand) {
                self.string_is_null(operand.into_struct_value())?
            } else {
                self.builder
                    .build_is_null(operand.into_pointer_value(), "is_null")
                    .unwrap()
            };
            Ok(is_null.into())
        } else if let Some(equality) =
            self.emit_union_literal_equality(lv, rv, left_expr, right_expr)?
        {
            Ok(equality)
        } else if lv.is_float_value() && rv.is_float_value() {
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
        } else {
            // Falling through used to reach for `into_float_value()` on
            // whatever arrived and panic the compiler. A comparison this
            // emitter cannot express is a gap to name, not a crash.
            Err(format!(
                "internal: cannot compare a `{}` with a `{}`",
                self.expr_type_hint(left_expr)
                    .map(|ty| ty.to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
                self.expr_type_hint(right_expr)
                    .map(|ty| ty.to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
            ))
        }
    }

    /// Comparing a union with one of its own literal variants, as a tag check.
    ///
    /// `status === "inactive"` over a `"active" | "inactive" | "pending"` is
    /// asking whether the tag is that variant's index. For a union of literals
    /// the tag *is* the value, so one `icmp` of a byte settles what would
    /// otherwise be a string comparison, and for a union that still carries a
    /// payload the tag check is still necessary, so this only claims the case
    /// where it is also sufficient: a variant that is a literal type.
    ///
    /// Returns `Ok(None)` when this is not that shape, so the caller goes on to
    /// the comparisons it already knew how to emit.
    fn emit_union_literal_equality(
        &mut self,
        lv: BasicValueEnum<'ctx>,
        rv: BasicValueEnum<'ctx>,
        left_expr: &Expr,
        right_expr: &Expr,
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        let union_side = |expr: &Expr| {
            self.expr_type_hint(expr)
                .map(|ty| self.resolve_type(&ty))
                .and_then(|ty| match transparent_codegen_type(&ty) {
                    Type::Union(variants) => Some(variants.clone()),
                    _ => None,
                })
        };
        let (variants, union_value, literal) = match (union_side(left_expr), union_side(right_expr))
        {
            (Some(variants), None) => (variants, lv, right_expr),
            (None, Some(variants)) => (variants, rv, left_expr),
            // Two unions, or neither: not this shape.
            _ => return Ok(None),
        };
        let Some(index) = variants.iter().position(
            |variant| matches!(variant, Type::Lit(value) if value.kind() == literal.kind()),
        ) else {
            return Ok(None);
        };
        if !union_value.is_struct_value() {
            return Ok(None);
        }
        let tag = self
            .builder
            .build_extract_value(union_value.into_struct_value(), 0, "eq.union.tag")
            .map_err(|error| error.to_string())?
            .into_int_value();
        Ok(Some(
            self.builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    self.context.i8_type().const_int(index as u64, false),
                    "eq.union.is",
                )
                .map_err(|error| error.to_string())?
                .into(),
        ))
    }

    /// Codegen for `ExprKind::ChainedComparison` (`a < b < c`, `a <= b == c`,
    /// ...): each term is emitted exactly once and its value reused by both
    /// comparisons it takes part in (so a term with a side effect never runs
    /// twice), and the whole chain short-circuits on the first failing
    /// comparison, same as the `t0 op0 t1 && t1 op1 t2 && ...` it desugars
    /// to conceptually. Mirrors `emit_short_circuit_boolean`'s PHI-based
    /// short-circuit, generalized from two operands to a chain of terms.
    pub(super) fn emit_chained_comparison(
        &mut self,
        terms: &[Expr],
        ops: &[BinOp],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: chained comparison outside function")?;
        let merge_block = self.context.append_basic_block(function, "chaincmp.merge");

        // One hint for the whole chain (the first term with a known type),
        // the same trick `emit_binop` uses for a single pair, so an
        // untyped numeric literal at either end widens to match a
        // concretely-typed term in the middle (`0 < temp < 100`). Sound
        // because the type checker already required every adjacent pair to
        // be comparable before codegen ever sees this chain.
        let hint = terms.iter().find_map(|term| self.expr_type_hint(term));
        let is_unsigned = hint.as_ref().map(is_unsigned_int_type).unwrap_or(false);
        let emit_term = |this: &mut Self, term: &Expr| -> Result<BasicValueEnum<'ctx>, String> {
            match &hint {
                Some(expected) => this.emit_expr_as(term, expected),
                None => this.emit_expr(term),
            }
        };

        let mut prev_value = emit_term(self, &terms[0])?;
        let mut incoming: Vec<(BasicValueEnum<'ctx>, BasicBlock<'ctx>)> =
            Vec::with_capacity(ops.len());
        for (i, op) in ops.iter().enumerate() {
            let next_value = emit_term(self, &terms[i + 1])?;
            let cmp = match op {
                BinOp::Gt => {
                    let (int_predicate, float_predicate) = if is_unsigned {
                        (IntPredicate::UGT, inkwell::FloatPredicate::OGT)
                    } else {
                        (IntPredicate::SGT, inkwell::FloatPredicate::OGT)
                    };
                    self.emit_comparison(
                        prev_value,
                        next_value,
                        int_predicate,
                        float_predicate,
                        "chaincmp.gt",
                    )?
                }
                BinOp::Lt => {
                    let (int_predicate, float_predicate) = if is_unsigned {
                        (IntPredicate::ULT, inkwell::FloatPredicate::OLT)
                    } else {
                        (IntPredicate::SLT, inkwell::FloatPredicate::OLT)
                    };
                    self.emit_comparison(
                        prev_value,
                        next_value,
                        int_predicate,
                        float_predicate,
                        "chaincmp.lt",
                    )?
                }
                BinOp::Gte => {
                    let (int_predicate, float_predicate) = if is_unsigned {
                        (IntPredicate::UGE, inkwell::FloatPredicate::OGE)
                    } else {
                        (IntPredicate::SGE, inkwell::FloatPredicate::OGE)
                    };
                    self.emit_comparison(
                        prev_value,
                        next_value,
                        int_predicate,
                        float_predicate,
                        "chaincmp.gte",
                    )?
                }
                BinOp::Lte => {
                    let (int_predicate, float_predicate) = if is_unsigned {
                        (IntPredicate::ULE, inkwell::FloatPredicate::OLE)
                    } else {
                        (IntPredicate::SLE, inkwell::FloatPredicate::OLE)
                    };
                    self.emit_comparison(
                        prev_value,
                        next_value,
                        int_predicate,
                        float_predicate,
                        "chaincmp.lte",
                    )?
                }
                BinOp::Eq => {
                    self.emit_value_equality(prev_value, next_value, &terms[i], &terms[i + 1])?
                }
                _ => unreachable!("chained comparisons only ever use <, <=, >, >=, =="),
            }
            .into_int_value();

            let current_block = self.builder.get_insert_block().unwrap();
            if i + 1 == ops.len() {
                self.builder
                    .build_unconditional_branch(merge_block)
                    .unwrap();
                incoming.push((cmp.into(), current_block));
            } else {
                let next_block = self.context.append_basic_block(function, "chaincmp.next");
                self.builder
                    .build_conditional_branch(cmp, next_block, merge_block)
                    .unwrap();
                incoming.push((cmp.into(), current_block));
                self.builder.position_at_end(next_block);
                prev_value = next_value;
            }
        }

        self.builder.position_at_end(merge_block);
        let phi = self
            .builder
            .build_phi(self.context.bool_type(), "chaincmp")
            .unwrap();
        for (value, block) in &incoming {
            phi.add_incoming(&[(value, *block)]);
        }
        Ok(phi.as_basic_value())
    }

    pub(super) fn emit_comparison(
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

    pub(super) fn emit_string_equality(
        &self,
        left: StructValue<'ctx>,
        right: StructValue<'ctx>,
        equal: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let are_equal = self.emit_string_equals(left, right, "string_equal")?;
        Ok(if equal {
            are_equal.into()
        } else {
            self.builder
                .build_not(are_equal, "string_not_equal")
                .map_err(|error| error.to_string())?
                .into()
        })
    }

    fn http_status_arg(&self, arg: &Expr) -> Option<u16> {
        let Expr {
            kind: ExprKind::FieldAccess { object, field },
            ..
        } = arg
        else {
            return None;
        };
        let Expr {
            kind: ExprKind::Ident(enum_name),
            ..
        } = object.as_ref()
        else {
            return None;
        };
        self.enums.get(enum_name).and_then(|enum_info| {
            enum_info.members.iter().find_map(|(member, value)| {
                if member == field {
                    match value.kind() {
                        ExprKind::IntLit(value) => u16::try_from(*value).ok(),
                        _ => None,
                    }
                } else {
                    None
                }
            })
        })
    }

    /// The type of the value an expression will actually produce.
    ///
    /// Not the same as the declared type once a narrowing has unwrapped it:
    /// inside `if (inner.items)` the emitted value is the `string[]`, while the
    /// declaration still says `string[]?`. Reading the declared type there asked
    /// for a member of an optional, so neither `inner.items.length` nor
    /// `inner.tag.toUpperCase()` compiled at all, at any nesting depth.
    ///
    /// Narrowing is applied here, at the single place every consumer goes
    /// through, rather than at each of the twenty-odd sites that ask a receiver
    /// for its type: fixing them one at a time is how half of them stay broken.
    pub(super) fn expr_type_hint(&self, expr: &Expr) -> Option<Type> {
        let declared = self.declared_expr_type_hint(expr)?;
        let Type::Optional(inner) = transparent_codegen_type(&declared) else {
            return Some(declared);
        };
        let inner = (**inner).clone();
        let narrowed = super::statements::codegen_expression_path(expr)
            .is_some_and(|path| self.path_is_narrowed(&path));
        Some(if narrowed { inner } else { declared })
    }

    /// The type a field or binding was *declared* with, before any narrowing.
    ///
    /// Only optional chaining wants this: `a?.b` is about the optional itself.
    /// Everything else wants [`Self::expr_type_hint`], which describes the value
    /// that will actually be emitted.
    /// The value a tagged binding reads as, once a condition proved which
    /// variant it holds.
    ///
    /// A `Result` and a union differ only in how their variants are spelled, so
    /// two readers that each know one of them is a bug waiting to happen: the
    /// `Result` case fell through to loading the whole tagged value, and
    /// binding that to the payload's type wrote every byte of the union into a
    /// slot sized for the payload. That is a stack overwrite, not a wrong
    /// value, and it returned into whatever the overwrite left behind.
    fn load_narrowed_variant(
        &self,
        name: &str,
        ptr: PointerValue<'ctx>,
        resolved_ty: &Type,
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let variants = match resolved_ty {
            Type::Union(variants) => variants.clone(),
            Type::Result { success, error } => {
                vec![success.as_ref().clone(), error.as_ref().clone()]
            }
            _ => return None,
        };
        let concrete = self.load_concrete_type(name)?;
        if matches!(
            transparent_codegen_type(&concrete),
            Type::Union(_) | Type::Result { .. }
        ) {
            return None;
        }
        Some(self.load_union_payload(&variants, ptr, &concrete, name))
    }

    pub(super) fn declared_expr_type_hint(&self, expr: &Expr) -> Option<Type> {
        // `fetch.get(url)` is the same call as `fetch(url)` with the method
        // already chosen, so it answers with the same type, read from the same
        // declaration rather than repeated here. The name matched is the import
        // target: by the time an expression reaches code generation the module
        // loader has rewritten `fetch`, so a program's own local of that name
        // never becomes this.
        if let ExprKind::MethodCall { object, method, .. } = expr.kind() {
            if matches!(object.kind(), ExprKind::Ident(name) if name == "__tyrus_http_fetch")
                && tyrus_core::http_body::fetch_verb_method(method).is_some()
            {
                return tyrus_core::module_loader::native_target_return_type("__tyrus_http_fetch");
            }
            if matches!(object.kind(), ExprKind::Ident(name) if name == "__tyrus_http_fetch")
                && method == "stream"
            {
                return Some(Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Named("HttpClientStreamResponse".to_string())],
                });
            }
        }
        if let ExprKind::MethodCall { object, method, .. } = expr.kind() {
            if matches!(
                self.declared_expr_type_hint(object),
                Some(Type::Named(ref name)) if name == "HttpClientStreamResponse"
            ) {
                return match method.as_str() {
                    "status" => Some(Type::I32),
                    "ok" => Some(Type::Bool),
                    "header" => Some(Type::Optional(Box::new(Type::Str))),
                    "stream" => Some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Apply {
                            name: "ReadableStream".to_string(),
                            args: vec![Type::Array(Box::new(Type::U8))],
                        }],
                    }),
                    _ => None,
                };
            }
        }
        // What a response answers with. Every consumer asks here: the renderer,
        // which printed `ok()` as `1` without it because an `i1` with no type
        // behind it is just a small integer, and the reader of a `string?`,
        // which took the box `header()` returns and read the pointer itself as
        // the string, printing whatever followed it in memory.
        if let ExprKind::MethodCall {
            object,
            method,
            type_args,
            ..
        } = expr.kind()
        {
            if matches!(
                self.declared_expr_type_hint(object),
                Some(Type::Named(ref name)) if name == "HttpClientResponse"
            ) {
                return match method.as_str() {
                    "status" => Some(Type::I32),
                    "ok" => Some(Type::Bool),
                    "text" => Some(Type::Str),
                    "bytes" => Some(Type::Array(Box::new(Type::U8))),
                    "header" => Some(Type::Optional(Box::new(Type::Str))),
                    "json" => match type_args.as_slice() {
                        [Type::Named(name)] => Some(Type::Result {
                            success: Box::new(Type::Named(name.clone())),
                            error: Box::new(Type::Named("JsonError".to_string())),
                        }),
                        _ => None,
                    },
                    _ => None,
                };
            }
        }
        // Every `styleText` syntax produces a `string`.
        let is_style_text = |name: &str| name == "styleText" && self.load_var(name).is_none();
        if matches!(
            tyrus_core::style_text::as_style_text(expr, &is_style_text),
            Some(tyrus_core::style_text::StyleTextForm::Styled { .. })
        ) {
            return Some(Type::Str);
        }
        // `figlet(text, "font"?)` produces a `string`.
        let is_figlet = |name: &str| name == "figlet" && self.load_var(name).is_none();
        if matches!(
            tyrus_core::figlet::as_figlet(expr, &is_figlet),
            Some(tyrus_core::figlet::FigletForm::Rendered { .. })
        ) {
            return Some(Type::Str);
        }
        if let Expr {
            kind:
                ExprKind::MethodCall {
                    object,
                    method,
                    type_args,
                    args,
                    ..
                },
            ..
        } = expr
        {
            // `Type.fromJson(text)` produces a `Result`. Without this the hint
            // says nothing, and a caller that expects a `Result` wraps the
            // value in a second `Result` layer: the tag then reads as success
            // whatever happened, and the payload is read as the success type
            // while it actually holds the inner union. That is a crash on the
            // first string field, not a wrong value.
            if method == "fromJson" {
                if let ExprKind::Ident(type_name) = object.as_ref().kind() {
                    if self.declared_interfaces.contains_key(type_name.as_str()) {
                        return Some(Type::Result {
                            success: Box::new(Type::Named(type_name.clone())),
                            error: Box::new(Type::Named("JsonError".to_string())),
                        });
                    }
                }
            }
            // Enum variant constructor: `EnumName.Variant(args)` produces the
            // enum itself. This mirrors the dispatch in `emit_expr`, so the
            // hint stays in step with what is actually emitted.
            if let ExprKind::Ident(type_name) = object.as_ref().kind() {
                if let Some(enum_info) = self.enums.get(type_name) {
                    if enum_info.members.iter().any(|(member, _)| member == method) {
                        return Some(Type::Named(type_name.clone()));
                    }
                }
            }
            if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "Array")
                && self.load_var("Array").is_none()
            {
                match method.as_str() {
                    "isArray" => return Some(Type::Bool),
                    "of" => {
                        return self
                            .infer_array_literal_type(args)
                            .map(|element| Type::Array(Box::new(element)));
                    }
                    "from" => {
                        return args
                            .first()
                            .and_then(|source| self.expr_type_hint(source))
                            .and_then(|ty| match transparent_codegen_type(&ty) {
                                Type::Array(element) => {
                                    Some(Type::Array(Box::new(element.as_ref().clone())))
                                }
                                _ => None,
                            });
                    }
                    "withCapacity" => {
                        // Element type comes from the annotation context, not here.
                        return None;
                    }
                    _ => {}
                }
            }
            if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "Promise")
                && self.load_var("Promise").is_none()
            {
                match method.as_str() {
                    "reject" => {
                        return Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![type_args.first().cloned().unwrap_or(Type::Unknown)],
                        });
                    }
                    "resolve" => {
                        let payload = type_args.first().cloned().unwrap_or_else(|| {
                            args.first()
                                .and_then(|value| self.expr_type_hint(value))
                                .unwrap_or(Type::Void)
                        });
                        return Some(match payload {
                            Type::Apply { ref name, .. } if name == "Promise" => payload,
                            payload => Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![payload],
                            },
                        });
                    }
                    "all" => {
                        let payload = type_args
                            .first()
                            .cloned()
                            .or_else(|| self.promise_combinator_payload(args))
                            .unwrap_or(Type::Unknown);
                        return Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Array(Box::new(payload))],
                        });
                    }
                    "allSettled" => {
                        let payload = type_args
                            .first()
                            .cloned()
                            .or_else(|| self.promise_combinator_payload(args))
                            .unwrap_or(Type::Unknown);
                        return Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Array(Box::new(promise_settled_codegen_type(
                                payload,
                            )))],
                        });
                    }
                    "race" | "any" => {
                        return Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![type_args
                                .first()
                                .cloned()
                                .or_else(|| self.promise_combinator_payload(args))
                                .unwrap_or(Type::Unknown)],
                        });
                    }
                    "withResolvers" => {
                        let payload = type_args.first().cloned().unwrap_or(Type::Unknown);
                        return Some(Type::Object(vec![
                            Field {
                                name: "promise".to_string(),
                                ty: Type::Apply {
                                    name: "Promise".to_string(),
                                    args: vec![payload.clone()],
                                },
                                readonly: false,
                                optional: false,
                                decorators: Vec::new(),
                                span: Span::DUMMY,
                            },
                            Field {
                                name: "resolve".to_string(),
                                ty: Type::Function {
                                    params: vec![payload],
                                    ret: Box::new(Type::Void),
                                },
                                readonly: false,
                                optional: false,
                                decorators: Vec::new(),
                                span: Span::DUMMY,
                            },
                            Field {
                                name: "reject".to_string(),
                                ty: Type::Function {
                                    params: vec![Type::Named("Error".to_string())],
                                    ret: Box::new(Type::Void),
                                },
                                readonly: false,
                                optional: false,
                                decorators: Vec::new(),
                                span: Span::DUMMY,
                            },
                        ]));
                    }
                    _ => {}
                }
            }
            // `console.log`/`error`/`warn` return `void`, so a concise arrow
            // body like `() => console.log(x)` has an inferable return type
            // even though the call itself produces no value to type-hint from.
            if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "console")
                && self.load_var("console").is_none()
                && matches!(method.as_str(), "log" | "error" | "warn")
            {
                return Some(Type::Void);
            }
            if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "process")
                && self.load_var("process").is_none()
            {
                match method.as_str() {
                    "cwd" => return Some(Type::Str),
                    "uptime" => return Some(Type::U64),
                    "memoryUsage" => return Some(Type::Named("MemoryInfo".to_string())),
                    "cpuUsage" => return Some(Type::Named("CpuUsage".to_string())),
                    _ => {}
                }
            }
            // An extension method (`interface R at T { ... }`) lowers to a
            // plain function call, so the call's type is that function's
            // return type. Without this the call had no type at all: printing
            // one directly rendered a `boolean` result as `1`, while assigning
            // it to an annotated binding first printed `true`.
            if let Some(ty) = self.extension_method_return_type(object, method) {
                return Some(ty);
            }
            if let Some((automatic, receiver)) = self.automatic_data_method_for(object, method) {
                return match automatic {
                    tyrus_core::automatic_data_methods::AutomaticDataMethod::Copy => Some(receiver),
                    tyrus_core::automatic_data_methods::AutomaticDataMethod::Eq => Some(Type::Bool),
                    tyrus_core::automatic_data_methods::AutomaticDataMethod::Debug => {
                        Some(Type::Str)
                    }
                    _ => None,
                };
            }
        }
        match expr.kind() {
            ExprKind::ObjectLit(_) => None,
            ExprKind::Try(inner) => self.expr_type_hint(inner).and_then(|ty| match ty {
                Type::Result { success, .. } => Some(*success),
                _ => None,
            }),
            // The result of calling a function value is its return type.
            ExprKind::CallValue { callee, .. } => match self.expr_type_hint(callee) {
                Some(Type::Function { ret, .. }) => Some(*ret),
                _ => None,
            },
            ExprKind::ObjectUpdate { base, .. } => self.expr_type_hint(base),
            ExprKind::ArrayLit(values) => self
                .infer_array_literal_type(values)
                .map(|element| Type::Array(Box::new(element))),
            ExprKind::ArrayRepeat { value, .. } => self
                .expr_type_hint(value)
                .map(|element| Type::Array(Box::new(element))),
            ExprKind::FieldAccess { object, field } => {
                if self.is_process_env(object) {
                    return self.env_declared_type(field);
                }
                if self.is_process_namespace(object) {
                    match field.as_str() {
                        "argv" => return Some(Type::Array(Box::new(Type::Str))),
                        "pid" | "ppid" => return Some(Type::U32),
                        _ => {}
                    }
                }
                if let ExprKind::Ident(type_name) = object.as_ref().kind() {
                    if let Some(ty) = numeric_constant_type(type_name, field) {
                        return Some(ty);
                    }
                    // Enum member lowers to the enum's underlying representation.
                    if let Some(enum_info) = self.enums.get(type_name) {
                        if enum_info.members.iter().any(|(member, _)| member == field) {
                            return Some(enum_info.repr.clone());
                        }
                    }
                }
                let object_type = self.expr_type_hint(object)?;
                self.field_type_on(&object_type, field)
            }
            ExprKind::OptionalFieldAccess { object, field } => {
                // `receiver?.field` yields `T?` where `T` is the field's type on
                // the present receiver.
                let Type::Optional(inner) = self.expr_type_hint(object)? else {
                    return None;
                };
                let field_type = self.field_type_on(&inner, field)?;
                Some(match field_type {
                    already @ Type::Optional(_) => already,
                    field_type => Type::Optional(Box::new(field_type)),
                })
            }
            ExprKind::IndexAccess { object, .. } => {
                let object_type = self.expr_type_hint(object)?;
                match transparent_codegen_type(&object_type) {
                    Type::Array(element) => Some((**element).clone()),
                    Type::Map(_, value) => Some(Type::Optional(value.clone())),
                    Type::Tuple(elements) => {
                        let Expr {
                            kind: ExprKind::IndexAccess { index, .. },
                            ..
                        } = expr
                        else {
                            return None;
                        };
                        let Expr {
                            kind: ExprKind::IntLit(index),
                            ..
                        } = index.as_ref()
                        else {
                            return None;
                        };
                        elements.get(*index as usize).cloned()
                    }
                    _ => None,
                }
            }
            ExprKind::Ident(name) | ExprKind::Borrow { name, .. } => self
                .load_var(name)
                .map(|(_, ty)| {
                    if matches!(
                        transparent_codegen_type(&ty),
                        Type::Union(_) | Type::Optional(_)
                    ) {
                        self.load_concrete_type(name).unwrap_or(ty)
                    } else {
                        ty
                    }
                })
                .or_else(|| self.async_prescan_types.get(name).cloned())
                .or_else(|| {
                    // Crypto namespace identifiers are resolved by name.
                    match name.as_str() {
                        "digest" => Some(Type::Named("DigestNamespace".to_string())),
                        "hmac" => Some(Type::Named("HmacNamespace".to_string())),
                        "cipher" => Some(Type::Named("CipherNamespace".to_string())),
                        "rand" => Some(Type::Named("RandNamespace".to_string())),
                        "argon2" => Some(Type::Named("Argon2Namespace".to_string())),
                        "jwt" => Some(Type::Named("JwtNamespace".to_string())),
                        _ => None,
                    }
                })
                .or_else(|| {
                    // A named function used as a value has its declared type.
                    self.fn_signatures
                        .get(name)
                        .map(|(params, ret)| Type::Function {
                            params: params.clone(),
                            ret: Box::new(ret.clone()),
                        })
                }),
            ExprKind::IntLit(value) => Some(int_literal_type(*value)),
            ExprKind::UIntLit(_) => Some(Type::U128),
            ExprKind::FloatLit(_) => Some(Type::F64),
            ExprKind::DecimalLit(_) => Some(Type::Decimal),
            ExprKind::StrLit(_) | ExprKind::TemplateLit(_) => Some(Type::Str),
            ExprKind::RegexLit { .. } => Some(Type::Regex),
            ExprKind::NewSet { ty, initial } => {
                let element = ty
                    .clone()
                    .or_else(|| self.new_set_element_type(initial.as_deref()))?;
                Some(Type::Set(Box::new(element)))
            }
            ExprKind::NewMap {
                key,
                value,
                initial,
            } => {
                let (key, value) = match (key, value) {
                    (Some(key), Some(value)) => (key.clone(), value.clone()),
                    _ => self.new_map_entry_types(initial.as_deref())?,
                };
                Some(Type::Map(Box::new(key), Box::new(value)))
            }
            ExprKind::BoolLit(_) | ExprKind::Not(_) => Some(Type::Bool),
            ExprKind::Typeof(_) => Some(Type::Str),
            ExprKind::FnCall {
                callee,
                type_args,
                args,
                ..
            } => crate::cli::cli_prompt_return_type(callee)
                .or_else(|| (callee == tyrus_core::task::CANCEL_TARGET).then_some(Type::Bool))
                .or_else(|| (callee == tyrus_core::task::IS_CANCELLED_TARGET).then_some(Type::Bool))
                .or_else(|| (callee == "__tyrus_net_supportsIcmp").then_some(Type::Bool))
                .or_else(|| (callee == tyrus_core::task::SLEEP_TARGET).then_some(Type::Void))
                .or_else(|| {
                    (callee == tyrus_core::task::SLEEP_ASYNC_TARGET).then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Void],
                    })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::SPAWN_TARGET)
                        .then(|| args.first())
                        .flatten()
                        .and_then(|task| match task.kind() {
                            ExprKind::ArrowFn {
                                params, ret_type, ..
                            } => Some(self.resolve_type(&Type::Function {
                                params: params.iter().map(|p| p.ty.clone()).collect(),
                                ret: Box::new(ret_type.clone()),
                            })),
                            _ => self
                                .expr_type_hint(task)
                                .map(|task_ty| self.resolve_type(&task_ty)),
                        })
                        .and_then(|task_ty| match task_ty {
                            Type::Function { ret, .. } => {
                                crate::core::promise_payload_type(&ret).cloned()
                            }
                            _ => None,
                        })
                        .map(|payload| Type::Apply {
                            name: "JoinHandle".to_string(),
                            args: vec![payload],
                        })
                })
                .or_else(|| {
                    // `channel<T>` always needs an explicit type argument,
                    // its only parameter (`capacity?: usize`) never mentions
                    // `T`, so there is nothing to infer it from the way
                    // `spawn`'s task argument lets `spawn` infer its own `T`.
                    (callee == tyrus_core::task::CHANNEL_TARGET)
                        .then(|| type_args.first())
                        .flatten()
                        .map(|payload| {
                            Type::Tuple(vec![
                                Type::Apply {
                                    name: "Sender".to_string(),
                                    args: vec![payload.clone()],
                                },
                                Type::Apply {
                                    name: "Receiver".to_string(),
                                    args: vec![payload.clone()],
                                },
                            ])
                        })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::JOIN_ALL_TARGET)
                        .then(|| {
                            type_args.first().cloned().or_else(|| {
                                args.first()
                                    .and_then(|handles| self.expr_type_hint(handles))
                                    .and_then(|iterable| {
                                        match transparent_codegen_type(&iterable) {
                                            Type::Array(element) => {
                                                crate::core::join_handle_payload(element).cloned()
                                            }
                                            _ => None,
                                        }
                                    })
                            })
                        })
                        .flatten()
                        .map(|payload| Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Array(Box::new(payload))],
                        })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::RACE_TARGET)
                        .then(|| {
                            type_args.first().cloned().or_else(|| {
                                args.first()
                                    .and_then(|handles| self.expr_type_hint(handles))
                                    .and_then(|iterable| {
                                        match transparent_codegen_type(&iterable) {
                                            Type::Array(element) => {
                                                crate::core::join_handle_payload(element).cloned()
                                            }
                                            _ => None,
                                        }
                                    })
                            })
                        })
                        .flatten()
                        .map(|payload| Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![payload],
                        })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::TIMEOUT_TARGET)
                        .then(|| {
                            type_args.first().cloned().or_else(|| {
                                args.get(1)
                                    .and_then(|task| self.expr_type_hint(task))
                                    .and_then(|promise| {
                                        crate::core::promise_payload_type(transparent_codegen_type(
                                            &promise,
                                        ))
                                        .cloned()
                                    })
                            })
                        })
                        .flatten()
                        .map(|payload| Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![payload],
                        })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::MUTEX_TARGET)
                        .then(|| {
                            type_args.first().cloned().or_else(|| {
                                args.first().and_then(|value| self.expr_type_hint(value))
                            })
                        })
                        .flatten()
                        .map(|payload| Type::Apply {
                            name: "Mutex".to_string(),
                            args: vec![payload],
                        })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::RWLOCK_TARGET)
                        .then(|| {
                            type_args.first().cloned().or_else(|| {
                                args.first().and_then(|value| self.expr_type_hint(value))
                            })
                        })
                        .flatten()
                        .map(|payload| Type::Apply {
                            name: "RwLock".to_string(),
                            args: vec![payload],
                        })
                })
                .or_else(|| {
                    // `Semaphore` protects no value of its own, so unlike
                    // `Mutex`/`RwLock` above there is no payload type to
                    // infer from an argument or type argument.
                    (callee == tyrus_core::task::SEMAPHORE_TARGET)
                        .then_some(Type::Named("Semaphore".to_string()))
                })
                .or_else(|| self.algorithm_constructor_type(callee, type_args))
                // Every other `tyrus:algorithm` builtin answers with its
                // declared return type. This matters most where that type is
                // already `T?`: without it the call reads as untyped and the
                // binding boxes an optional a second time.
                .or_else(|| tyrus_core::algorithm::algorithm_target_return_type(callee))
                .or_else(|| {
                    (callee == "__tyrus_net_resolve").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Array(Box::new(Type::Str))],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_reverseLookup").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Str],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_http_connectWebSocket").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Named("WebSocket".to_string())],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_tcpConnect").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Named("TcpStream".to_string())],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_tcpListen").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Named("TcpListener".to_string())],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_udpBind").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Named("UdpSocket".to_string())],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_ping").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::U64],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_traceroute").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Array(Box::new(Type::Str))],
                    })
                })
                // Every remaining `tyrus:*` export answers with the return
                // type its module declares. The entries above predate this and
                // are the same answer written a second time; what made the
                // difference visible is that an export nobody remembered to
                // add here could not be bound without an annotation.
                .or_else(|| tyrus_core::module_loader::native_target_return_type(callee))
                .or_else(|| self.fn_signatures.get(callee).map(|(_, ret)| ret.clone()))
                .or_else(|| {
                    self.load_var(callee)
                        .map(|(_, ty)| ty)
                        .or_else(|| self.async_prescan_types.get(callee).cloned())
                        .and_then(|ty| match transparent_codegen_type(&ty) {
                            Type::Function { ret, .. } => Some((**ret).clone()),
                            _ => None,
                        })
                })
                .or_else(|| {
                    // Built-in conversions (only when not shadowed by a user fn).
                    if self.fn_signatures.contains_key(callee) || self.load_var(callee).is_some() {
                        return None;
                    }
                    match callee.as_str() {
                        tyrus_core::algorithm::QUICKSELECT_TARGET => {
                            Some(Type::Optional(Box::new(Type::I32)))
                        }
                        tyrus_core::algorithm::BINARY_SEARCH_TARGET
                        | tyrus_core::algorithm::INTERPOLATION_SEARCH_TARGET
                        | tyrus_core::algorithm::EXPONENTIAL_SEARCH_TARGET => {
                            Some(Type::Optional(Box::new(Type::Usize)))
                        }
                        tyrus_core::algorithm::KMP_SEARCH_TARGET
                        | tyrus_core::algorithm::Z_ALGORITHM_TARGET
                        | tyrus_core::algorithm::RABIN_KARP_TARGET
                        | tyrus_core::algorithm::BOYER_MOORE_TARGET => {
                            Some(Type::Array(Box::new(Type::Usize)))
                        }
                        tyrus_core::algorithm::AHO_CORASICK_TARGET => {
                            Some(Type::Array(Box::new(Type::Tuple(vec![
                                Type::Usize,
                                Type::Usize,
                            ]))))
                        }
                        tyrus_core::algorithm::LEVENSHTEIN_TARGET => Some(Type::Usize),
                        "String" => Some(Type::Str),
                        "isNaN" => Some(Type::Bool),
                        "parseInt" => Some(Type::Optional(Box::new(Type::I64))),
                        "parseDecimal" => Some(Type::Optional(Box::new(Type::Decimal))),
                        "parseFloat" | "Number" => Some(Type::Optional(Box::new(Type::F64))),
                        "__tyrus_process_exec" => Some(Type::Named("ChildProcess".to_string())),
                        "__tyrus_fs_readFileSync" => Some(Type::Str),
                        "__tyrus_fs_readdir" => {
                            Some(Type::Array(Box::new(Type::Named("DirEntry".to_string()))))
                        }
                        "__tyrus_fs_mkdir"
                        | "__tyrus_fs_rm"
                        | "__tyrus_fs_cp"
                        | "__tyrus_fs_mv"
                        | "__tyrus_fs_removeAll"
                        | "__tyrus_fs_chmod"
                        | "__tyrus_fs_chown"
                        | "__tyrus_fs_symlink"
                        | "__tyrus_fs_hard_link"
                        | "__tyrus_fs_atomic_write" => Some(Type::Void),
                        "__tyrus_fs_readlink"
                        | "__tyrus_fs_canonicalize"
                        | "__tyrus_fs_temp_file" => Some(Type::Str),
                        "__tyrus_fs_stat" => Some(Type::Named("FileStats".to_string())),
                        "__tyrus_fs_metadata" => Some(Type::Named("Metadata".to_string())),
                        "__tyrus_fs_disk_usage" => Some(Type::Named("DiskUsage".to_string())),
                        "__tyrus_fs_diff" => Some(Type::Named("DiffResult".to_string())),
                        "__tyrus_fs_temp_dir" => Some(Type::Named("TempDir".to_string())),
                        "__tyrus_fs_watch" => Some(Type::Named("FSWatcher".to_string())),
                        "__tyrus_fs_glob" | "__tyrus_fs_search" => {
                            Some(Type::Array(Box::new(Type::Str)))
                        }
                        "__tyrus_fs_mime" => Some(Type::Optional(Box::new(Type::Str))),
                        "__tyrus_os_hostname"
                        | "__tyrus_os_release"
                        | "__tyrus_os_systemName"
                        | "__tyrus_os_locale"
                        | "__tyrus_os_language"
                        | "__tyrus_os_userName"
                        | "__tyrus_os_homeDir"
                        | "__tyrus_os_cacheDir"
                        | "__tyrus_os_configDir"
                        | "__tyrus_os_dataDir"
                        | "__tyrus_os_tempDir"
                        | "__tyrus_os_appDataDir" => Some(Type::Str),
                        "__tyrus_os_desktopDir"
                        | "__tyrus_os_documentsDir"
                        | "__tyrus_os_whoami"
                        | "__tyrus_os_clipboardRead" => Some(Type::Optional(Box::new(Type::Str))),
                        "__tyrus_os_userInfo" => Some(Type::Named("UserInfo".to_string())),
                        "__tyrus_os_cpus" => {
                            Some(Type::Array(Box::new(Type::Named("CpuInfo".to_string()))))
                        }
                        "__tyrus_os_networkInterfaces" => Some(Type::Array(Box::new(Type::Named(
                            "NetworkInterface".to_string(),
                        )))),
                        "__tyrus_os_totalMem" | "__tyrus_os_freeMem" | "__tyrus_os_uptime" => {
                            Some(Type::U64)
                        }
                        "__tyrus_os_loadAvg" => Some(Type::Array(Box::new(Type::F64))),
                        "__tyrus_os_battery" => Some(Type::Optional(Box::new(Type::Named(
                            "BatteryInfo".to_string(),
                        )))),
                        "__tyrus_os_cpuTemp" => Some(Type::Optional(Box::new(Type::F32))),
                        "__tyrus_net_parseIpAddress" => Some(Type::Optional(Box::new(
                            Type::Named("IpAddress".to_string()),
                        ))),
                        "__tyrus_net_parseSocketAddress" => Some(Type::Optional(Box::new(
                            Type::Named("SocketAddress".to_string()),
                        ))),
                        "__tyrus_os_notify"
                        | "__tyrus_os_requestAttention"
                        | "__tyrus_os_revealInFolder"
                        | "__tyrus_os_openUrl"
                        | "__tyrus_os_trash"
                        | "__tyrus_os_clipboardWrite"
                        | "__tyrus_os_preventSleep"
                        | "__tyrus_os_allowSleep" => Some(Type::Void),
                        "__tyrus_os_isDarkMode"
                        | "__tyrus_os_isScreenLocked"
                        | "__tyrus_os_isSessionLocked"
                        | "__tyrus_os_accessibleColorContrast"
                        | "__tyrus_os_hasCapability" => Some(Type::Bool),
                        "__tyrus_os_systemFonts" => {
                            Some(Type::Array(Box::new(Type::Named("FontInfo".to_string()))))
                        }
                        "__tyrus_os_terminalSize" => {
                            Some(Type::Optional(Box::new(Type::Tuple(vec![
                                Type::U16,
                                Type::U16,
                            ]))))
                        }
                        "__tyrus_os_platform" => Some(Type::Named("OsPlatform".to_string())),
                        "__tyrus_os_arch" => Some(Type::Named("OsArch".to_string())),
                        "__tyrus_temporal_timezone_from" => {
                            Some(Type::Named("TimeZone".to_string()))
                        }
                        "__tyrus_temporal_instant_now"
                        | "__tyrus_temporal_instant_fromEpochMilliseconds" => {
                            Some(Type::Named("Instant".to_string()))
                        }
                        "__tyrus_temporal_zonedDateTime_from" => {
                            Some(Type::Named("ZonedDateTime".to_string()))
                        }
                        "__tyrus_temporal_zonedDateTime_toInstant" => {
                            Some(Type::Named("Instant".to_string()))
                        }
                        "__tyrus_temporal_zonedDateTime_toString" => Some(Type::Str),
                        "__tyrus_temporal_instant_toZonedDateTime" => {
                            Some(Type::Named("ZonedDateTime".to_string()))
                        }
                        "__tyrus_temporal_plainDate_fromFields"
                        | "__tyrus_temporal_plainDate_with"
                        | "__tyrus_temporal_plainDate_subtractDuration" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_plainTime_fromFields"
                        | "__tyrus_temporal_plainTime_subtractDuration" => {
                            Some(Type::Named("PlainTime".to_string()))
                        }
                        "__tyrus_temporal_plainDate_until"
                        | "__tyrus_temporal_plainDate_since"
                        | "__tyrus_temporal_plainTime_until"
                        | "__tyrus_temporal_plainTime_since"
                        | "__tyrus_temporal_zonedDateTime_until" => {
                            Some(Type::Named("Duration".to_string()))
                        }
                        "__tyrus_temporal_zonedDateTime_equals" => Some(Type::Bool),
                        "__tyrus_temporal_zonedDateTime_addDuration" => {
                            Some(Type::Named("ZonedDateTime".to_string()))
                        }
                        "__tyrus_temporal_zonedDateTime_format" => Some(Type::Str),
                        "__tyrus_temporal_plainDateTime_from"
                        | "__tyrus_temporal_plainDateTime_fromFields"
                        | "__tyrus_temporal_plainDateTime_with"
                        | "__tyrus_temporal_plainDateTime_addDuration"
                        | "__tyrus_temporal_plainDateTime_subtractDuration" => {
                            Some(Type::Named("PlainDateTime".to_string()))
                        }
                        "__tyrus_temporal_plainDateTime_toString" => Some(Type::Str),
                        "__tyrus_temporal_plainDateTime_equals" => Some(Type::Bool),
                        "__tyrus_temporal_plainDateTime_until"
                        | "__tyrus_temporal_plainDateTime_since" => {
                            Some(Type::Named("Duration".to_string()))
                        }
                        "__tyrus_temporal_plainDate_untilWithOptions"
                        | "__tyrus_temporal_plainDate_sinceWithOptions"
                        | "__tyrus_temporal_plainTime_untilWithOptions"
                        | "__tyrus_temporal_plainTime_sinceWithOptions"
                        | "__tyrus_temporal_plainDateTime_untilWithOptions"
                        | "__tyrus_temporal_plainDateTime_sinceWithOptions" => {
                            Some(Type::Named("Duration".to_string()))
                        }
                        "__tyrus_temporal_plainYearMonth_from"
                        | "__tyrus_temporal_plainYearMonth_fromFields"
                        | "__tyrus_temporal_plainYearMonth_add" => {
                            Some(Type::Named("PlainYearMonth".to_string()))
                        }
                        "__tyrus_temporal_plainYearMonth_toString" => Some(Type::Str),
                        "__tyrus_temporal_plainMonthDay_from"
                        | "__tyrus_temporal_plainMonthDay_fromFields" => {
                            Some(Type::Named("PlainMonthDay".to_string()))
                        }
                        "__tyrus_temporal_plainMonthDay_toString" => Some(Type::Str),
                        "__tyrus_temporal_plainMonthDay_toPlainDate" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_instant_toEpochMilliseconds" => Some(Type::I64),
                        "__tyrus_temporal_instant_toString" => Some(Type::Str),
                        "__tyrus_temporal_instant_addDuration"
                        | "__tyrus_temporal_instant_subtractDuration" => {
                            Some(Type::Named("Instant".to_string()))
                        }
                        "__tyrus_temporal_plainDate_from" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_plainDate_toString" => Some(Type::Str),
                        "__tyrus_temporal_plainDate_equals" => Some(Type::Bool),
                        "__tyrus_temporal_plainDate_addDays" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_plainDate_dayOfWeek"
                        | "__tyrus_temporal_plainDate_dayOfYear" => Some(Type::U32),
                        "__tyrus_temporal_plainDate_addMonths"
                        | "__tyrus_temporal_plainDate_addYears" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_plainDate_daysUntil" => Some(Type::I64),
                        "__tyrus_temporal_plainTime_from" => {
                            Some(Type::Named("PlainTime".to_string()))
                        }
                        "__tyrus_temporal_plainTime_toString" => Some(Type::Str),
                        "__tyrus_temporal_plainTime_equals" => Some(Type::Bool),
                        "__tyrus_temporal_plainTime_addSeconds" => {
                            Some(Type::Named("PlainTime".to_string()))
                        }
                        "__tyrus_temporal_plainTime_secondsUntil" => Some(Type::I64),
                        "__tyrus_temporal_plainTime_addNanoseconds" => {
                            Some(Type::Named("PlainTime".to_string()))
                        }
                        "__tyrus_temporal_plainTime_nanosecondsUntil" => Some(Type::I64),
                        "__tyrus_temporal_duration_fromFields" => {
                            Some(Type::Named("Duration".to_string()))
                        }
                        "__tyrus_temporal_duration_total" => Some(Type::I64),
                        "__tyrus_temporal_duration_round" => {
                            Some(Type::Named("Duration".to_string()))
                        }
                        "__tyrus_temporal_plainDate_addDuration" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_plainTime_addDuration" => {
                            Some(Type::Named("PlainTime".to_string()))
                        }
                        tyrus_core::crypto::TIMING_SAFE_EQUAL_TARGET => Some(Type::Bool),
                        "tyrus_math_is_prime" | "tyrus_math_approx_equal" => Some(Type::Bool),
                        _ => None,
                    }
                }),
            ExprKind::BinOp { op, left, right } => {
                // Comparisons and `in`/`instanceof`-style operators yield a
                // boolean; `??` yields the non-optional inner type.
                match op {
                    BinOp::Gt
                    | BinOp::Lt
                    | BinOp::Gte
                    | BinOp::Lte
                    | BinOp::Eq
                    | BinOp::Neq
                    | BinOp::And
                    | BinOp::Or => Some(Type::Bool),
                    BinOp::NullCoalesce => match self.expr_type_hint(left) {
                        Some(Type::Optional(inner)) => Some(*inner),
                        other => other.or_else(|| self.expr_type_hint(right)),
                    },
                    _ => self
                        .expr_type_hint(left)
                        .or_else(|| self.expr_type_hint(right)),
                }
            }
            ExprKind::Pipeline { left, right } => {
                if tyrus_core::ast::contains_outer_topic(right) {
                    self.expr_type_hint(right)
                } else {
                    let call = tyrus_core::ast::desugar_pipeline(left, right)?;
                    self.expr_type_hint(&call)
                }
            }
            ExprKind::Topic => self.topic_values.last().map(|(_, ty)| ty.clone()),
            ExprKind::Unwrap(inner) => self.expr_type_hint(inner).map(|ty| match ty {
                Type::Optional(inner) => *inner,
                other => other,
            }),
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            }
            | ExprKind::OptionalMethodCall {
                object,
                method,
                args,
                ..
            } => {
                // `X.fromArray(...)` static constructors on native `tyrus:algorithm`
                // types are reached with the type name as the receiver, which has
                // no value type of its own to hint from.
                if method == "fromArray" {
                    if let ExprKind::Ident(type_name) = object.kind() {
                        let element = args
                            .first()
                            .and_then(|source| self.expr_type_hint(source))
                            .and_then(|source_ty| match transparent_codegen_type(&source_ty) {
                                Type::Array(element) => Some((**element).clone()),
                                _ => None,
                            })
                            .unwrap_or(Type::Unknown);
                        return Some(match type_name.as_str() {
                            "BitSet" | tyrus_core::algorithm::BIT_SET_NEW_TARGET => Type::BitSet,
                            "LinkedList" | tyrus_core::algorithm::LINKED_LIST_NEW_TARGET => {
                                Type::LinkedList(Box::new(element))
                            }
                            "DoubleLinkedList"
                            | tyrus_core::algorithm::DOUBLE_LINKED_LIST_NEW_TARGET => {
                                Type::DoubleLinkedList(Box::new(element))
                            }
                            _ => return None,
                        });
                    }
                }
                // `x.toString()` on any primitive scalar is a string.
                if method == "toString" && args.is_empty() {
                    if let Some(ty) = self.expr_type_hint(object) {
                        let scalar = transparent_codegen_type(&ty);
                        if matches!(scalar, Type::Str | Type::Bool)
                            || is_integer_type(scalar)
                            || is_float_type(scalar)
                        {
                            return Some(Type::Str);
                        }
                    }
                }
                let object_type = self.expr_type_hint(object)?;
                // `copy()` returns whatever it was called on, and saying so here
                // is what stops the result being boxed a second time: an
                // `Optional` copy is already an optional, and a binding that did
                // not know that wrapped the clone's box in another box. The
                // value then read as absent, silently, and the compiler was
                // telling the reader to write `.copy()` in exactly that place.
                if method == "copy" && args.is_empty() {
                    return Some(object_type);
                }
                let (object_type, optional) = match object_type {
                    Type::Optional(inner) => (*inner, true),
                    other => (other, false),
                };
                if matches!(method.as_str(), "pick" | "omit") {
                    if let (Some(fields), Some(keys)) = (
                        self.declared_fields(&object_type),
                        args.first().and_then(|argument| {
                            crate::methods::static_object_projection_keys(
                                argument,
                                self.expr_type_hint(argument),
                            )
                        }),
                    ) {
                        let fields = fields
                            .into_iter()
                            .filter(|field| {
                                let selected = keys.iter().any(|key| key == &field.name);
                                if method == "pick" {
                                    selected
                                } else {
                                    !selected
                                }
                            })
                            .collect();
                        return Some(Type::Object(fields));
                    }
                }
                if let Type::Apply {
                    name,
                    args: type_args,
                } = &object_type
                {
                    if name == "HttpReply"
                        && matches!(
                            method.as_str(),
                            "setCookie"
                                | "clearCookie"
                                | "setCookies"
                                | "clearCookies"
                                | "header"
                                | "appendHeader"
                                | "removeHeader"
                                | "type"
                        )
                    {
                        return Some(object_type.clone());
                    }
                    if name == "HttpReply" && method == "status" {
                        let status = args.first().and_then(|arg| self.http_status_arg(arg));
                        let schema = status.and_then(|status| {
                            type_args
                                .first()
                                .and_then(|reply| http_reply_schema_for_status(reply, status))
                        });
                        if let (Some(status), Some(schema)) = (status, schema) {
                            return Some(Type::Apply {
                                name: "__HttpReplyStatus".to_string(),
                                args: vec![
                                    Type::Lit(Box::new(Expr::synthetic(ExprKind::IntLit(
                                        status as i128,
                                    )))),
                                    schema,
                                ],
                            });
                        }
                    }
                    if (name == "HttpReply" || name == "__HttpReplyStatus") && method == "send" {
                        return Some(Type::Void);
                    }
                }
                if let Type::Map(key, value) = transparent_codegen_type(&object_type) {
                    let (key, value) = (key.as_ref().clone(), value.as_ref().clone());
                    return match method.as_str() {
                        "get" => Some(Type::Optional(Box::new(value))),
                        "set" => Some(Type::Map(Box::new(key), Box::new(value))),
                        "getOrInsert" => Some(Type::MutRef(Box::new(value))),
                        "has" | "delete" => Some(Type::Bool),
                        "keys" => Some(Type::Array(Box::new(key))),
                        "values" => Some(Type::Array(Box::new(value))),
                        "entries" => Some(Type::Array(Box::new(Type::Tuple(vec![key, value])))),
                        _ => None,
                    };
                }
                if let Type::Set(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "add" => Some(Type::Set(Box::new(element))),
                        "has" | "delete" => Some(Type::Bool),
                        "values" => Some(Type::Array(Box::new(element))),
                        _ => None,
                    };
                }
                if let Type::BinaryHeap(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "pop" | "peek" => Some(Type::Optional(Box::new(element))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "push" | "clear" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::BinomialHeap(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "pop" | "peek" => Some(Type::Optional(Box::new(element))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "push" | "clear" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::UnionFind(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "find" | "setCount" => Some(element),
                        "union" | "connected" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::Counter(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "count" => Some(Type::I32),
                        "total" => Some(Type::I32),
                        "unique" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "add" | "remove" | "clear" => Some(Type::Void),
                        "mostCommon" => {
                            Some(Type::Array(Box::new(Type::Tuple(vec![element, Type::I32]))))
                        }
                        _ => None,
                    };
                }
                if let Type::Deque(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "pushFront" | "pushBack" | "clear" => Some(Type::Void),
                        "popFront" | "popBack" => Some(Type::Optional(Box::new(element))),
                        "peekFront" | "peekBack" => Some(Type::Optional(Box::new(element))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::FenwickTree = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "add" => Some(Type::Void),
                        "sum" => Some(Type::I32),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::BubbleSort = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "step" | "done" | "swapped" => Some(Type::Bool),
                        "run" | "values" => Some(Type::Array(Box::new(Type::I32))),
                        "left" | "right" | "pass" | "comparisons" | "swaps" => Some(Type::Usize),
                        "reset" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::SegmentTree = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "update" => Some(Type::Void),
                        "query" => Some(Type::I32),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::SegmentTreeLazy = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "updateRange" => Some(Type::Void),
                        "query" => Some(Type::I32),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::AvlTree(_)
                | Type::RedBlackTree(_)
                | Type::SplayTree(_)
                | Type::Treap(_) = transparent_codegen_type(&object_type)
                {
                    return match method.as_str() {
                        "insert" => Some(Type::Void),
                        "contains" => Some(Type::Bool),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::SortedSet(element) = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "insert" | "remove" | "contains" => Some(Type::Bool),
                        "min" | "max" => Some(Type::Optional(Box::new((**element).clone()))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "clear" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::SkipList(element) = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "insert" | "remove" | "contains" => Some(Type::Bool),
                        "min" | "max" => Some(Type::Optional(Box::new((**element).clone()))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "clear" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::SortedMap(key, value) = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "set" => Some(Type::Void),
                        "get" => Some(Type::Optional(Box::new((**value).clone()))),
                        "has" | "delete" => Some(Type::Bool),
                        "min" | "max" => Some(Type::Optional(Box::new((**key).clone()))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "clear" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::Graph(node, weight) = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "addEdge" | "addNode" => Some(Type::Void),
                        "removeNode" | "removeEdge" | "hasNode" | "hasEdge" => Some(Type::Bool),
                        "edge" => Some(Type::Optional(Box::new((**weight).clone()))),
                        "neighbors" | "nodes" => Some(Type::Array(Box::new((**node).clone()))),
                        "degree" | "nodeCount" | "edgeCount" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "edges" => Some(Type::Array(Box::new(Type::Tuple(vec![
                            (**node).clone(),
                            (**node).clone(),
                            (**weight).clone(),
                        ])))),
                        "reverse" => Some(Type::Graph(
                            Box::new((**node).clone()),
                            Box::new((**weight).clone()),
                        )),
                        "mapEdges" => {
                            let new_weight = args
                                .first()
                                .and_then(|callback| {
                                    self.infer_callback_return_type(callback, &[(**weight).clone()])
                                })
                                .unwrap_or_else(|| (**weight).clone());
                            Some(Type::Graph(
                                Box::new((**node).clone()),
                                Box::new(new_weight),
                            ))
                        }
                        "mapNodes" => {
                            let new_node = args
                                .first()
                                .and_then(|callback| {
                                    self.infer_callback_return_type(callback, &[(**node).clone()])
                                })
                                .unwrap_or_else(|| (**node).clone());
                            Some(Type::Graph(
                                Box::new(new_node),
                                Box::new((**weight).clone()),
                            ))
                        }
                        "toDot" | "toString" => Some(Type::Str),
                        _ => None,
                    };
                }
                if let Type::SparseTable = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "query" => Some(Type::I32),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::BitSet = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "set" | "flip" | "clear" => Some(Type::Void),
                        "get" | "isSubset" | "isSuperset" => Some(Type::Bool),
                        "count" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "union" | "intersection" | "difference" | "complement" => {
                            Some(Type::BitSet)
                        }
                        _ => None,
                    };
                }
                if let Type::Trie = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "insert" | "clear" => Some(Type::Void),
                        "search" | "startsWith" | "isEmpty" => Some(Type::Bool),
                        "len" => Some(Type::Usize),
                        _ => None,
                    };
                }
                if let Type::Lca = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "query" => Some(Type::Usize),
                        _ => None,
                    };
                }
                if let Type::Hld = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "queryPath" => Some(Type::Array(Box::new(Type::Tuple(vec![
                            Type::Usize,
                            Type::Usize,
                        ])))),
                        "position" | "head" => Some(Type::Usize),
                        _ => None,
                    };
                }
                if let Type::Centroid = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "parentOf" => Some(Type::Optional(Box::new(Type::Usize))),
                        "depth" => Some(Type::Usize),
                        _ => None,
                    };
                }
                if let Type::SuffixTree = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "getSuffixArray" => Some(Type::Array(Box::new(Type::Usize))),
                        _ => None,
                    };
                }
                if let Type::BloomFilter = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "insert" => Some(Type::Void),
                        "contains" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::LinkedList(element) | Type::DoubleLinkedList(element) =
                    transparent_codegen_type(&object_type)
                {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "pushFront" | "pushBack" | "clear" => Some(Type::Void),
                        "popFront" | "popBack" | "front" | "back" => {
                            Some(Type::Optional(Box::new(element)))
                        }
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::Range(_) = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "contains" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::Char = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "toUpperCase" | "toLowerCase" => Some(Type::Char),
                        "isDigit" | "isAlphabetic" | "isAlphanumeric" | "isWhitespace" => {
                            Some(Type::Bool)
                        }
                        "toString" => Some(Type::Str),
                        _ => None,
                    };
                }
                if let Type::Str = transparent_codegen_type(&object_type) {
                    let result = match method.as_str() {
                        "charAt" => Some(Type::Str),
                        "chars" => Some(Type::Array(Box::new(Type::Char))),
                        "graphemes" => Some(Type::Array(Box::new(Type::Str))),
                        "charCodeAt" => Some(Type::I32),
                        "indexOf" | "lastIndexOf" => Some(Type::I64),
                        "includes" | "startsWith" | "endsWith" => Some(Type::Bool),
                        "match" => Some(Type::Optional(Box::new(Type::Array(Box::new(Type::Str))))),
                        "search" => Some(Type::I32),
                        "slice" | "substring" => Some(Type::Str),
                        "trim" | "trimStart" | "trimEnd" => Some(Type::Str),
                        "toLowerCase" | "toUpperCase" => Some(Type::Str),
                        "split" => Some(Type::Array(Box::new(Type::Str))),
                        "matchAll" => Some(Type::Array(Box::new(Type::Array(Box::new(Type::Str))))),
                        "concat" => Some(Type::Str),
                        "replace" => Some(Type::Str),
                        "repeat" => Some(Type::Str),
                        "padStart" | "padEnd" => Some(Type::Str),
                        "count" => Some(Type::Usize),
                        _ => None,
                    };
                    return result.map(|ty| {
                        if optional {
                            match ty {
                                Type::Optional(_) => ty,
                                other => Type::Optional(Box::new(other)),
                            }
                        } else {
                            ty
                        }
                    });
                }
                if let Type::Regex = transparent_codegen_type(&object_type) {
                    let result = match method.as_str() {
                        "test" => Some(Type::Bool),
                        "exec" => Some(Type::Optional(Box::new(Type::Array(Box::new(Type::Str))))),
                        "execAll" => Some(Type::Optional(Box::new(Type::Array(Box::new(
                            Type::Array(Box::new(Type::Str)),
                        ))))),
                        "toString" => Some(Type::Str),
                        _ => None,
                    };
                    return result.map(|ty| {
                        if optional {
                            match ty {
                                Type::Optional(_) => ty,
                                other => Type::Optional(Box::new(other)),
                            }
                        } else {
                            ty
                        }
                    });
                }
                if let Type::Apply {
                    name,
                    args: promise_args,
                } = &object_type
                {
                    if name == "Promise" && promise_args.len() == 1 {
                        let payload = promise_args[0].clone();
                        let result = match method.as_str() {
                            "then" => self
                                .infer_callback_return_type(args.first()?, &[payload])
                                .map(|returned| match returned {
                                    Type::Apply { name, args }
                                        if name == "Promise" && args.len() == 1 =>
                                    {
                                        Type::Apply { name, args }
                                    }
                                    returned => Type::Apply {
                                        name: "Promise".to_string(),
                                        args: vec![returned],
                                    },
                                }),
                            "catch" => {
                                let recovered = self.infer_callback_return_type(
                                    args.first()?,
                                    &[Type::Named("Error".to_string())],
                                )?;
                                let recovered = match recovered {
                                    Type::Apply { name, args }
                                        if name == "Promise" && args.len() == 1 =>
                                    {
                                        args[0].clone()
                                    }
                                    recovered => recovered,
                                };
                                Some(Type::Apply {
                                    name: "Promise".to_string(),
                                    args: vec![if recovered == payload {
                                        payload
                                    } else {
                                        Type::Union(vec![payload, recovered])
                                    }],
                                })
                            }
                            "finally" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![payload],
                            }),
                            _ => None,
                        };
                        return result;
                    }
                    if name == "JoinHandle" && promise_args.len() == 1 && method == "join" {
                        return Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![promise_args[0].clone()],
                        });
                    }
                    if name == "Sender" && promise_args.len() == 1 {
                        return match method.as_str() {
                            "send" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![Type::Void],
                            }),
                            "trySend" => Some(Type::Bool),
                            _ => None,
                        };
                    }
                    if name == "Receiver" && promise_args.len() == 1 {
                        let payload = promise_args[0].clone();
                        return match method.as_str() {
                            "recv" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![Type::Optional(Box::new(payload))],
                            }),
                            "tryRecv" => Some(Type::Optional(Box::new(payload))),
                            "close" => Some(Type::Void),
                            _ => None,
                        };
                    }
                    if name == "Mutex" && promise_args.len() == 1 {
                        let guard = Type::Apply {
                            name: "MutexGuard".to_string(),
                            args: vec![promise_args[0].clone()],
                        };
                        return match method.as_str() {
                            "lock" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![guard],
                            }),
                            "tryLock" => Some(Type::Optional(Box::new(guard))),
                            _ => None,
                        };
                    }
                    if name == "RwLock" && promise_args.len() == 1 {
                        let read_guard = Type::Apply {
                            name: "RwReadGuard".to_string(),
                            args: vec![promise_args[0].clone()],
                        };
                        let write_guard = Type::Apply {
                            name: "RwWriteGuard".to_string(),
                            args: vec![promise_args[0].clone()],
                        };
                        return match method.as_str() {
                            "read" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![read_guard],
                            }),
                            "write" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![write_guard],
                            }),
                            "tryRead" => Some(Type::Optional(Box::new(read_guard))),
                            "tryWrite" => Some(Type::Optional(Box::new(write_guard))),
                            _ => None,
                        };
                    }
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "HttpRouter")
                    && method == "start"
                {
                    return Some(Type::Named("HttpServer".to_string()));
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "HttpServer")
                {
                    return match method.as_str() {
                        "close" | "closed" => Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Void],
                        }),
                        "port" => Some(Type::I32),
                        _ => None,
                    };
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "WebSocket")
                {
                    let promise_of = |payload: Type| Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![payload],
                    };
                    return match method.as_str() {
                        "stream" => Some(promise_of(Type::Apply {
                            name: "DuplexStream".to_string(),
                            args: vec![
                                Type::Array(Box::new(Type::U8)),
                                Type::Array(Box::new(Type::U8)),
                            ],
                        })),
                        "receive" => Some(promise_of(Type::Optional(Box::new(Type::Named(
                            "WebSocketMessage".to_string(),
                        ))))),
                        "sendText" | "sendBytes" | "close" => Some(promise_of(Type::Void)),
                        "protocol" => Some(Type::Str),
                        "closeCode" => Some(Type::Optional(Box::new(Type::I32))),
                        _ => None,
                    };
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "ChildProcess")
                {
                    return match method.as_str() {
                        "wait" => Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::I32],
                        }),
                        "kill" => Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Void],
                        }),
                        _ => None,
                    };
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "TcpStream")
                    && method == "stream"
                {
                    return Some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Apply {
                            name: "DuplexStream".to_string(),
                            args: vec![
                                Type::Array(Box::new(Type::U8)),
                                Type::Array(Box::new(Type::U8)),
                            ],
                        }],
                    });
                }
                // Stream methods answer with the same promises the checker
                // gives them. Without a hint, an array literal of them had no
                // element type: `Promise.all([a.pipeTo(b), c.pipeTo(d)])` failed
                // in codegen as if the array were empty.
                if let Type::Apply { name, args } = transparent_codegen_type(&object_type) {
                    let promise_of = |payload: Type| {
                        Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![payload],
                        })
                    };
                    match (name.as_str(), args.as_slice(), method.as_str()) {
                        ("ReadableStream", [item], "read") => {
                            return promise_of(Type::Optional(Box::new(item.clone())));
                        }
                        ("ReadableStream", [_], "pipeTo" | "close")
                        | ("WritableStream", [_], "write" | "close")
                        | ("DuplexStream" | "TransformStream", [_, _], "close") => {
                            return promise_of(Type::Void);
                        }
                        _ => {}
                    }
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "Semaphore")
                {
                    let permit = Type::Named("SemaphorePermit".to_string());
                    return match method.as_str() {
                        "acquire" => Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![permit],
                        }),
                        "tryAcquire" => Some(Type::Optional(Box::new(permit))),
                        _ => None,
                    };
                }
                // A native `tyrus:algorithm` type answers its methods through the
                // interface field list, so the codegen never needs a per-method
                // table to infer a method call's return type (which also feeds
                // `console.log` rendering and nullish-coalescing operands).
                if let Type::Named(name) = transparent_codegen_type(&object_type) {
                    let method_return = tyrus_core::algorithm::algorithm_interface_fields()
                        .iter()
                        .find(|(interface, _)| interface == name)
                        .and_then(|(_, fields)| fields.iter().find(|field| field.name == *method))
                        .and_then(|field| match &field.ty {
                            Type::Function { ret, .. } => Some(self.resolve_type(ret)),
                            _ => None,
                        });
                    if let Some(returned) = method_return {
                        return Some(returned);
                    }
                }
                // A tuple reaches the array surface through its unified element,
                // so the method return types below resolve exactly as they do for
                // an array. `transparent_codegen_type` also lets a `readonly`
                // receiver through: it is a rule, not a representation.
                let element: Box<Type> = match transparent_codegen_type(&object_type) {
                    Type::Array(element) => element.clone(),
                    Type::Tuple(elements) => {
                        let resolved = elements
                            .iter()
                            .map(|element| self.resolve_type(element))
                            .collect::<Vec<_>>();
                        Box::new(
                            tyrus_core::type_checker::tuple_sequence(&resolved)
                                .element()?
                                .clone(),
                        )
                    }
                    _ => return None,
                };
                let result = match method.as_str() {
                    "map" => self
                        .infer_callback_return_type(
                            args.first()?,
                            &[
                                (*element).clone(),
                                Type::Usize,
                                Type::Array(element.clone()),
                            ],
                        )
                        .map(|result| Type::Array(Box::new(result))),
                    "flatMap" => self
                        .infer_callback_return_type(
                            args.first()?,
                            &[
                                (*element).clone(),
                                Type::Usize,
                                Type::Array(element.clone()),
                            ],
                        )
                        .and_then(|result| match result {
                            Type::Array(inner) => Some(Type::Array(inner)),
                            _ => None,
                        }),
                    "filter" | "sort" | "toSorted" | "sortedBy" | "unique" | "uniqueBy" => {
                        Some(Type::Array(element))
                    }
                    // These mirror `TypeChecker`'s own return types for the
                    // functional methods (`type_checker/functional_arrays.rs`).
                    // Leaving them out did not fail loudly: the hint fell back to
                    // `Type::Unknown`, and `console.log` of such a call printed
                    // nothing at all, since the printer dispatches on the hint.
                    "partition" => Some(Type::Tuple(vec![
                        Type::Array(element.clone()),
                        Type::Array(element),
                    ])),
                    "windows" => Some(Type::Array(Box::new(Type::Array(element)))),
                    "scan" => self
                        .codegen_expr_type(args.first()?)
                        .map(|accumulator| Type::Array(Box::new(accumulator))),
                    "groupBy" => self
                        .infer_callback_return_type(args.first()?, &[(*element).clone()])
                        .map(|key| Type::Map(Box::new(key), Box::new(Type::Array(element)))),
                    "cartesianProduct" => {
                        match transparent_codegen_type(&self.expr_type_hint(args.first()?)?) {
                            Type::Array(other) => Some(Type::Array(Box::new(Type::Tuple(vec![
                                (*element).clone(),
                                (**other).clone(),
                            ])))),
                            _ => None,
                        }
                    }
                    "zip" => match transparent_codegen_type(&self.expr_type_hint(args.first()?)?) {
                        Type::Array(other) => Some(Type::Array(Box::new(Type::Tuple(vec![
                            (*element).clone(),
                            (**other).clone(),
                        ])))),
                        _ => None,
                    },
                    "transpose" => match transparent_codegen_type(element.as_ref()) {
                        Type::Array(inner) => {
                            Some(Type::Array(Box::new(Type::Array(inner.clone()))))
                        }
                        _ => None,
                    },
                    "some" | "every" => Some(Type::Bool),
                    "find" | "findLast" => Some(Type::Optional(element)),
                    "findIndex" | "findLastIndex" => Some(Type::I64),
                    "forEach" => Some(Type::Void),
                    "reduce" | "reduceRight" => args
                        .get(1)
                        .and_then(|initial| self.codegen_expr_type(initial))
                        .or_else(|| Some((*element).clone())),
                    "flat" => match *element {
                        Type::Array(inner) => Some(Type::Array(inner)),
                        other => Some(Type::Array(Box::new(other))),
                    },
                    "push" | "unshift" => Some(Type::Usize),
                    "pop" | "shift" => Some(Type::Optional(element)),
                    "splice" => Some(Type::Array(element)),
                    "indexOf" | "lastIndexOf" => Some(Type::I64),
                    "includes" | "equals" => Some(Type::Bool),
                    "count" => Some(Type::Usize),
                    "toggle" | "toggleAll" => Some(Type::Array(element)),
                    "reverse" | "slice" | "concat" | "fill" | "copyWithin" | "toReversed"
                    | "shuffle" | "sample" | "with" | "values" => Some(Type::Array(element)),
                    "splitAt" => Some(Type::Tuple(vec![
                        Type::Array(element.clone()),
                        Type::Array(element),
                    ])),
                    "at" => Some(Type::Optional(element)),
                    "keys" => Some(Type::Array(Box::new(Type::Usize))),
                    "entries" => Some(Type::Array(Box::new(Type::Tuple(vec![
                        Type::Usize,
                        *element,
                    ])))),
                    "join" => Some(Type::Str),
                    "first" | "last" => Some(Type::Optional(element)),
                    "random" => Some(*element),
                    "sum" | "product" => Some(*element),
                    "avg" => Some(Type::Optional(Box::new(
                        if matches!(transparent_codegen_type(element.as_ref()), Type::F128) {
                            Type::F128
                        } else {
                            Type::F64
                        },
                    ))),
                    "rotate" => Some(Type::Array(element)),
                    "sumBy" => None,
                    "avgBy" => Some(Type::Optional(Box::new(Type::F64))),
                    _ => None,
                };
                result.map(|ty| {
                    if optional {
                        match ty {
                            Type::Optional(_) => ty,
                            other => Type::Optional(Box::new(other)),
                        }
                    } else {
                        ty
                    }
                })
            }
            ExprKind::Null | ExprKind::None | ExprKind::ArrowFn { .. } | ExprKind::If { .. } => {
                None
            }
            ExprKind::Loop { body } => self.loop_value_type_hint(body),
            ExprKind::Neg(inner) | ExprKind::BitNot(inner) => self.expr_type_hint(inner),
            ExprKind::PrefixIncr(inner)
            | ExprKind::PostfixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::PostfixDecr(inner) => self.expr_type_hint(inner),
            ExprKind::Ternary { then_expr, .. } => self.expr_type_hint(then_expr),
            ExprKind::TypeAssert { ty, .. } => Some(ty.clone()),
            // `as const` gives the expression a type of its own, literal types,
            // and a fixed-length tuple for an array literal. The hint has to come
            // from the same rule the checker used, or codegen would lay the value
            // out as the untouched inner expression instead.
            ExprKind::ConstAssert(inner) => {
                Some(tyrus_core::type_checker::const_assertion_type(inner))
            }
            ExprKind::Comptime(inner) => self.expr_type_hint(inner),
            ExprKind::Spread(inner) => self.expr_type_hint(inner),
            ExprKind::Await(inner) => {
                let promise = self.expr_type_hint(inner)?;
                match transparent_codegen_type(&promise) {
                    Type::Apply { name, args } if name == "Promise" && args.len() == 1 => {
                        args.first().cloned()
                    }
                    _ => None,
                }
            }
            ExprKind::In { .. } => Some(Type::Bool),
            ExprKind::Is { .. } => Some(Type::Bool),
            ExprKind::Range { start, end, .. } => {
                let element = self
                    .expr_type_hint(start)
                    .or_else(|| self.expr_type_hint(end))?;
                Some(Type::Range(Box::new(element)))
            }
            ExprKind::ChainedComparison { .. } => Some(Type::Bool),
        }
    }

    /// The type a `loop` expression produces: the first `break value`'s type at
    /// the loop's own break level, or `None` when the loop is value-less. The
    /// type checker has already rejected mixed value/value-less breaks, so the
    /// first one found decides. Nested loops, switches and arrow functions own
    /// their breaks, so they are not descended into.
    fn loop_value_type_hint(&self, body: &[Stmt]) -> Option<Type> {
        for statement in body {
            match statement.kind() {
                StmtKind::Break(Some(value)) => {
                    let ty = self.expr_type_hint(value);
                    if ty.is_some() {
                        return ty;
                    }
                }
                StmtKind::Break(None) | StmtKind::Continue => return None,
                StmtKind::Expr(expression) => {
                    if let ExprKind::If {
                        cond: _,
                        then_block,
                        else_block,
                    } = expression.kind()
                    {
                        if let Some(ty) = self.loop_value_type_hint(then_block) {
                            return Some(ty);
                        }
                        if let Some(else_block) = else_block {
                            if let Some(ty) = self.loop_value_type_hint(else_block) {
                                return Some(ty);
                            }
                        }
                    }
                }
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                } => {
                    if let Some(ty) = self.loop_value_type_hint(try_body) {
                        return Some(ty);
                    }
                    if let Some(ty) = self.loop_value_type_hint(catch_body) {
                        return Some(ty);
                    }
                    if let Some(finally_body) = finally_body {
                        if let Some(ty) = self.loop_value_type_hint(finally_body) {
                            return Some(ty);
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// The concrete type a `tyrus:algorithm` native constructor produces,
    /// given its renamed runtime target and explicit type arguments. Kept in
    /// sync with the constructor arms in `emit_expr` (`__tyrus_algorithm_*_new`).
    fn algorithm_constructor_type(&self, callee: &str, type_args: &[Type]) -> Option<Type> {
        use tyrus_core::algorithm::*;
        let elem = || type_args.first().cloned().unwrap_or(Type::Unknown);
        let pair = || {
            (
                type_args.first().cloned().unwrap_or(Type::Unknown),
                type_args.get(1).cloned().unwrap_or(Type::Unknown),
            )
        };
        Some(match callee {
            UNION_FIND_NEW_TARGET => Type::UnionFind(Box::new(elem())),
            BINARY_HEAP_NEW_TARGET => Type::BinaryHeap(Box::new(elem())),
            BINOMIAL_HEAP_NEW_TARGET => Type::BinomialHeap(Box::new(elem())),
            COUNTER_NEW_TARGET => Type::Counter(Box::new(elem())),
            COUNTER_FROM_ARRAY_TARGET => Type::Counter(Box::new(elem())),
            DEQUE_NEW_TARGET => Type::Deque(Box::new(elem())),
            FENWICK_TREE_NEW_TARGET => Type::FenwickTree,
            BUBBLE_SORT_INFO_TARGET => Type::Named("BubbleSortInfo".to_string()),
            BINARY_SEARCH_INFO_TARGET => Type::Named("SearchInfo".to_string()),
            INTERPOLATION_SEARCH_INFO_TARGET => Type::Named("InterpolationSearchInfo".to_string()),
            EXPONENTIAL_SEARCH_INFO_TARGET => Type::Named("ExponentialSearchInfo".to_string()),
            QUICKSELECT_INFO_TARGET => Type::Named("SelectionInfo".to_string()),
            DIJKSTRA_INFO_TARGET => Type::Named("DijkstraInfo".to_string()),
            A_STAR_INFO_TARGET => Type::Named("AStarInfo".to_string()),
            BELLMAN_FORD_INFO_TARGET => Type::Named("BellmanFordInfo".to_string()),
            SPFA_INFO_TARGET => Type::Named("SpfaInfo".to_string()),
            JOHNSON_INFO_TARGET => Type::Named("JohnsonInfo".to_string()),
            FLOYD_WARSHALL_INFO_TARGET => Type::Named("FloydWarshallInfo".to_string()),
            KRUSKAL_INFO_TARGET => Type::Named("KruskalInfo".to_string()),
            PRIM_INFO_TARGET => Type::Named("PrimInfo".to_string()),
            BORUVKA_INFO_TARGET => Type::Named("BoruvkaInfo".to_string()),
            STEINER_TREE_INFO_TARGET => Type::Named("SteinerTreeInfo".to_string()),
            EDMONDS_KARP_INFO_TARGET => Type::Named("EdmondsKarpInfo".to_string()),
            DINIC_INFO_TARGET => Type::Named("DinicInfo".to_string()),
            PUSH_RELABEL_INFO_TARGET => Type::Named("PushRelabelInfo".to_string()),
            MIN_CUT_INFO_TARGET => Type::Named("MinCutInfo".to_string()),
            MIN_COST_MAX_FLOW_INFO_TARGET => Type::Named("MinCostMaxFlowInfo".to_string()),
            TOPOLOGICAL_KAHN_INFO_TARGET => Type::Named("TopologicalSortKahnInfo".to_string()),
            TOPOLOGICAL_DFS_INFO_TARGET => Type::Named("TopologicalSortDfsInfo".to_string()),
            TARJAN_SCC_INFO_TARGET => Type::Named("TarjanSccInfo".to_string()),
            KOSARAJU_SCC_INFO_TARGET => Type::Named("KosarajuSccInfo".to_string()),
            FLEURY_EULERIAN_INFO_TARGET => Type::Named("FleuryEulerianInfo".to_string()),
            HIERHOLZER_EULERIAN_INFO_TARGET => Type::Named("HierholzerEulerianInfo".to_string()),
            FIND_BRIDGES_INFO_TARGET => Type::Named("FindBridgesInfo".to_string()),
            FIND_CUT_VERTICES_INFO_TARGET => Type::Named("FindCutVerticesInfo".to_string()),
            BICONNECTED_COMPONENTS_INFO_TARGET => {
                Type::Named("BiconnectedComponentsInfo".to_string())
            }
            EDMONDS_BLOSSOM_INFO_TARGET => Type::Named("EdmondsBlossomInfo".to_string()),
            HUNGARIAN_INFO_TARGET => Type::Named("HungarianInfo".to_string()),
            BUBBLE_SORT_NEW_TARGET => Type::BubbleSort,
            SEGMENT_TREE_NEW_TARGET => Type::SegmentTree,
            SPARSE_TABLE_NEW_TARGET => Type::SparseTable,
            SEGMENT_TREE_LAZY_NEW_TARGET => Type::SegmentTreeLazy,
            BIT_SET_NEW_TARGET => Type::BitSet,
            BIT_SET_FROM_ARRAY_TARGET => Type::BitSet,
            TRIE_NEW_TARGET => Type::Trie,
            SUFFIX_TREE_NEW_TARGET => Type::SuffixTree,
            LCA_NEW_TARGET => Type::Lca,
            HLD_NEW_TARGET => Type::Hld,
            CENTROID_NEW_TARGET => Type::Centroid,
            BLOOM_FILTER_NEW_TARGET => Type::BloomFilter,
            LINKED_LIST_NEW_TARGET => Type::LinkedList(Box::new(elem())),
            LINKED_LIST_FROM_ARRAY_TARGET => Type::LinkedList(Box::new(elem())),
            DOUBLE_LINKED_LIST_NEW_TARGET => Type::DoubleLinkedList(Box::new(elem())),
            DOUBLE_LINKED_LIST_FROM_ARRAY_TARGET => Type::DoubleLinkedList(Box::new(elem())),
            AVL_TREE_NEW_TARGET => Type::AvlTree(Box::new(elem())),
            RED_BLACK_TREE_NEW_TARGET => Type::RedBlackTree(Box::new(elem())),
            SPLAY_TREE_NEW_TARGET => Type::SplayTree(Box::new(elem())),
            TREAP_NEW_TARGET => Type::Treap(Box::new(elem())),
            SORTED_SET_NEW_TARGET => Type::SortedSet(Box::new(elem())),
            SKIP_LIST_NEW_TARGET => Type::SkipList(Box::new(elem())),
            SORTED_MAP_NEW_TARGET => Type::SortedMap(Box::new(pair().0), Box::new(pair().1)),
            GRAPH_NEW_TARGET => Type::Graph(Box::new(pair().0), Box::new(pair().1)),
            _ => return None,
        })
    }

    /// Infer the declared type of a `const`/`let` initializer written without an
    /// annotation (`Type::Infer`). Mirrors the type checker: integer literals
    /// widen to `i64` and `i128` as needed, object literals require one unique
    /// exact interface match, and everything else uses `expr_type_hint`.
    /// The type of `field` read off a receiver of type `object_type`. Shared by
    /// `obj.field` and `obj?.field`.
    pub(super) fn field_type_on(&self, object_type: &Type, field: &str) -> Option<Type> {
        if matches!(
            transparent_codegen_type(object_type),
            Type::Map(_, _)
                | Type::Set(_)
                | Type::BinaryHeap(_)
                | Type::BinomialHeap(_)
                | Type::UnionFind(_)
        ) && field == "size"
        {
            return Some(Type::Usize);
        }
        if matches!(transparent_codegen_type(object_type), Type::Array(_))
            && matches!(field, "length" | "capacity")
        {
            return Some(Type::Usize);
        }
        if matches!(transparent_codegen_type(object_type), Type::Str) && field == "length" {
            return Some(Type::Usize);
        }
        // The sides of a composite stream are typed by its arguments, the same
        // way their emission reads them: without this a method called on
        // `duplex.writable` had no receiver type and could not be dispatched.
        if let Type::Apply { name, args } = transparent_codegen_type(object_type) {
            let side = match (name.as_str(), args.as_slice(), field) {
                ("DuplexStream", [read, _], "readable")
                | ("TransformStream", [_, read], "readable") => {
                    Some(("ReadableStream", read.clone()))
                }
                ("DuplexStream", [_, write], "writable")
                | ("TransformStream", [write, _], "writable") => {
                    Some(("WritableStream", write.clone()))
                }
                _ => None,
            };
            if let Some((stream, item)) = side {
                return Some(Type::Apply {
                    name: stream.to_string(),
                    args: vec![item],
                });
            }
        }
        if matches!(transparent_codegen_type(object_type), Type::Regex) {
            return Some(match field {
                "source" | "flags" => Type::Str,
                "global" | "ignoreCase" | "multiline" | "dotAll" | "sticky" | "unicode"
                | "hasIndices" => Type::Bool,
                "lastIndex" => Type::I32,
                _ => return None,
            });
        }
        match transparent_codegen_type(object_type) {
            Type::Named(name) => self
                .interfaces
                .get(name)?
                .iter()
                .find(|candidate| candidate.name == *field)
                .map(field_storage_type),
            Type::Object(fields) => fields
                .iter()
                .find(|candidate| candidate.name == *field)
                .map(field_storage_type),
            _ => None,
        }
    }

    /// The payload a `Promise` combinator settles with, read off the promises it is
    /// given: `Promise.all([task()])` is a `Promise<T[]>` without anyone writing `T`.
    fn promise_combinator_payload(&self, args: &[Expr]) -> Option<Type> {
        let iterable = args.first().and_then(|arg| self.expr_type_hint(arg))?;
        let Type::Array(element) = transparent_codegen_type(&iterable) else {
            return None;
        };
        crate::core::promise_payload_type(transparent_codegen_type(element)).cloned()
    }

    pub(super) fn infer_decl_type(&self, value: &Expr) -> Option<Type> {
        if matches!(value.kind(), ExprKind::UIntLit(_)) {
            return None;
        }
        if let Some(literal) = codegen_const_int(value) {
            if literal < i128::from(i64::MIN) || literal > i128::from(i64::MAX) {
                return Some(Type::I128);
            }
            if literal < i128::from(i32::MIN) || literal > i128::from(i32::MAX) {
                return Some(Type::I64);
            }
        }
        match value.kind() {
            ExprKind::MethodCall { object, method, .. } if method == "toJson" => self
                .expr_type_hint(object)
                .filter(|ty| matches!(transparent_codegen_type(ty), Type::Named(name) if self.declared_interfaces.contains_key(name)))
                .map(|_| Type::Str),
            ExprKind::MethodCall { object, method, .. }
                if method == "fromJson"
                    && matches!(object.kind(), ExprKind::Ident(name) if self.declared_interfaces.contains_key(name)) =>
            {
                let ExprKind::Ident(name) = object.kind() else {
                    unreachable!("the guard requires an interface identifier");
                };
                Some(Type::Result {
                    success: Box::new(Type::Named(name.clone())),
                    error: Box::new(Type::Named("JsonError".to_string())),
                })
            }
            ExprKind::ObjectLit(fields) => {
                let mut inferred = Vec::with_capacity(fields.len());
                for (name, field_value) in fields {
                    inferred.push(Field {
                        name: name.clone(),
                        ty: self.infer_decl_type(field_value)?,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    });
                }
                self.infer_exact_interface_type(&inferred)
            }
            _ => self.expr_type_hint(value),
        }
    }

    fn infer_exact_interface_type(&self, actual_fields: &[Field]) -> Option<Type> {
        let mut matches = self
            .interfaces
            .iter()
            .filter(|(_, fields)| exact_codegen_interface_match(fields, actual_fields))
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        matches.sort();
        (matches.len() == 1).then(|| Type::Named(matches.remove(0)))
    }

    /// Resolve the concrete type of a variable binding for code generation,
    /// inferring it from the initializer when the annotation was omitted
    /// (`Type::Infer`). Used for both module-level globals and locals so the
    /// two paths stay consistent.
    pub(super) fn resolve_binding_type(
        &self,
        ty: &Type,
        value: Option<&Expr>,
    ) -> Result<Type, String> {
        if !matches!(ty, Type::Infer) {
            return Ok(self.resolve_type(ty));
        }
        let value = value.ok_or_else(|| {
            "internal: inferred binding without an initializer reached code generation".to_string()
        })?;
        // A bare arrow function infers a function type from its signature.
        if let Expr {
            kind: ExprKind::ArrowFn {
                params, ret_type, ..
            },
            ..
        } = value
        {
            return Ok(self.resolve_type(&Type::Function {
                params: params.iter().map(|p| p.ty.clone()).collect(),
                ret: Box::new(ret_type.clone()),
            }));
        }
        let inferred = self.infer_decl_type(value).ok_or_else(|| {
            format!(
                "error: cannot infer a type for binding `{}`; add an explicit `: type` annotation",
                expr_display(value)
            )
        })?;
        Ok(self.resolve_type(&inferred))
    }

    pub(super) fn declare_int_pow(&mut self, int_type: IntType<'ctx>) -> FunctionValue<'ctx> {
        let name = format!("__tyrus_pow_i{}", int_type.get_bit_width());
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
        self.emit_runtime_panic("error: integer exponent must be non-negative");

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

    fn emit_incr_decr(
        &mut self,
        inner: &Expr,
        is_dec: bool,
        is_post: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let val = self.emit_expr(inner)?;
        let (ptr, ty) = self.load_var_for_mutation(inner)?;
        let llvm_ty = self.llvm_type(&ty);
        let one = self.numeric_one(llvm_ty);
        let result = if val.is_int_value() {
            let int_val = val.into_int_value();
            let one_int = one.into_int_value();
            if is_dec {
                self.builder
                    .build_int_sub(int_val, one_int, "decr")
                    .unwrap()
                    .into()
            } else {
                self.builder
                    .build_int_add(int_val, one_int, "incr")
                    .unwrap()
                    .into()
            }
        } else {
            let float_val = val.into_float_value();
            let one_float = one.into_float_value();
            if is_dec {
                self.builder
                    .build_float_sub(float_val, one_float, "decr")
                    .unwrap()
                    .into()
            } else {
                self.builder
                    .build_float_add(float_val, one_float, "incr")
                    .unwrap()
                    .into()
            }
        };
        self.builder.build_store(ptr, result).unwrap();
        if is_post {
            Ok(val)
        } else {
            Ok(result)
        }
    }

    /// Whether a ternary arm can be evaluated unconditionally, which is what
    /// `select` does: both arms run and the condition only picks the result.
    ///
    /// That is sound only for an arm that computes nothing observable. The bar
    /// is deliberately low, a literal, a scalar already sitting in a slot, a
    /// constant ordinal, because everything above it can be observed. In
    /// particular arithmetic is excluded even though it looks pure: the codegen
    /// guards `+`, `-` and `*` with an overflow check that aborts the program,
    /// so `flag ? a * b : 0` under a `select` would abort on an overflow the
    /// branching form never reaches.
    fn ternary_arm_is_branchless(&self, expr: &Expr) -> bool {
        match expr.kind() {
            ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_) => true,
            // A load from a slot that is live at the branch, so reading it on
            // the path that would not have taken it observes nothing.
            ExprKind::Ident(name) => self.load_var(name).is_some(),
            ExprKind::FieldAccess { object, field } => {
                let ExprKind::Ident(name) = object.kind() else {
                    return false;
                };
                numeric_constant_type(name, field).is_some()
                    || self
                        .enums
                        .get(name)
                        .is_some_and(|info| info.members.iter().any(|(member, _)| member == field))
            }
            _ => false,
        }
    }

    /// The scalar types a branchless ternary is allowed to produce. `f128` is
    /// left out because it is not a machine register here, and every non-scalar
    /// type is left out because a `select` over it would move ownership of an
    /// allocation without anyone deciding which arm owned it.
    fn ternary_branchless_type(&self, ty: &Type) -> bool {
        is_integer_type(ty)
            || matches!(
                transparent_codegen_type(ty),
                Type::Bool | Type::Char | Type::F32 | Type::F64
            )
    }

    /// The type both ternary arms have to be emitted at, when one of them is a
    /// bare integer literal and the other is wider.
    ///
    /// An integer literal with nothing to pin it down is emitted as `i32`, so
    /// `n > 3 ? 0 : n` with `n: i64` used to build a `phi i32` fed by an `i64`,
    /// invalid IR, and a compile error on a program that is perfectly well
    /// typed. The literal is the arm with no width of its own, so it is the one
    /// that moves.
    fn ternary_common_arm_type(&mut self, then_expr: &Expr, else_expr: &Expr) -> Option<Type> {
        let then_ty = self.expr_type_hint(then_expr)?;
        let else_ty = self.expr_type_hint(else_expr)?;
        if then_ty == else_ty || !is_integer_type(&then_ty) || !is_integer_type(&else_ty) {
            return None;
        }
        // Only an untyped literal is retyped. Two arms that each carry a width
        // of their own disagreeing is a type error, and silently widening one
        // of them here would hide it instead of reporting it.
        let then_is_literal = Self::is_bare_integer_literal(then_expr);
        let else_is_literal = Self::is_bare_integer_literal(else_expr);
        match (then_is_literal, else_is_literal) {
            (true, false) => Some(else_ty),
            (false, true) => Some(then_ty),
            _ => None,
        }
    }

    fn is_bare_integer_literal(expr: &Expr) -> bool {
        match expr.kind() {
            ExprKind::IntLit(_) | ExprKind::UIntLit(_) => true,
            ExprKind::Neg(inner) => Self::is_bare_integer_literal(inner),
            _ => false,
        }
    }

    fn emit_ternary(
        &mut self,
        cond: &Expr,
        then_expr: &Expr,
        else_expr: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let current_fn = self
            .builder
            .get_insert_block()
            .and_then(|b| b.get_parent())
            .ok_or("internal: ternary outside function")?;
        let cond_val = self.emit_condition_value(cond)?;
        let arm_ty = self.ternary_common_arm_type(then_expr, else_expr);

        // Branchless form: with both arms free of side effects and of the same
        // scalar type, the three basic blocks and the phi collapse into one
        // `select`, which the backend lowers to a conditional move. No branch
        // means nothing for the CPU to mispredict, the win is on unpredictable
        // conditions, exactly where a branch costs the most.
        //
        // A condition that narrows an optional is excluded: the narrowing only
        // holds inside the truthy branch, and a `select` has no inside.
        if Self::detect_optional_presence_narrowing(cond).is_none()
            && self.ternary_arm_is_branchless(then_expr)
            && self.ternary_arm_is_branchless(else_expr)
        {
            // Either the arms already agree on a type, or `arm_ty` says what
            // they agree on once the bare literal among them is widened.
            let unified = match arm_ty.clone() {
                Some(ty) => Some(ty),
                None => match (
                    self.expr_type_hint(then_expr),
                    self.expr_type_hint(else_expr),
                ) {
                    (Some(then_ty), Some(else_ty)) if then_ty == else_ty => Some(then_ty),
                    _ => None,
                },
            };
            if let Some(unified) = unified {
                if self.ternary_branchless_type(&unified) {
                    let then_val = self.emit_ternary_arm(then_expr, arm_ty.as_ref())?;
                    let else_val = self.emit_ternary_arm(else_expr, arm_ty.as_ref())?;
                    if then_val.get_type() == else_val.get_type() {
                        return Ok(self
                            .builder
                            .build_select(cond_val, then_val, else_val, "tern.select")
                            .unwrap());
                    }
                    // The types agreed and the emitted widths did not. Fall
                    // through to the branching form, which coerces per branch;
                    // the two values just emitted are dead loads of live slots.
                }
            }
        }

        let then_bb = self.context.append_basic_block(current_fn, "tern.then");
        let else_bb = self.context.append_basic_block(current_fn, "tern.else");
        let merge_bb = self.context.append_basic_block(current_fn, "tern.merge");

        self.builder
            .build_conditional_branch(cond_val, then_bb, else_bb)
            .unwrap();

        self.builder.position_at_end(then_bb);
        // An optional-presence condition narrows the variable to its present
        // type in the truthy branch, so `u ? u.field : x` reads `u` as `T`.
        self.push_scope();
        if let Some(name) = Self::detect_optional_presence_narrowing(cond) {
            if let Some(concrete) = self.optional_present_type(&name) {
                self.store_concrete_type(&name, concrete);
            }
        }
        let then_val = self.emit_ternary_arm(then_expr, arm_ty.as_ref())?;
        // A native call result recorded here is tracked against `then_val`,
        // an SSA value local to `then_bb`, it would not dominate a later
        // use once control reaches `merge_bb` (reachable through `else_bb`
        // too). Detach it now so nothing downstream tries to read it there;
        // re-attached to the phi below, which does dominate every later use.
        let then_owned = self.take_owned_native_result_with_type(then_val);
        self.pop_scope();
        let then_end = self.builder.get_insert_block().unwrap();
        self.builder.build_unconditional_branch(merge_bb).unwrap();

        self.builder.position_at_end(else_bb);
        let else_val = self.emit_ternary_arm(else_expr, arm_ty.as_ref())?;
        let else_owned = self.take_owned_native_result_with_type(else_val);
        let else_end = self.builder.get_insert_block().unwrap();
        self.builder.build_unconditional_branch(merge_bb).unwrap();

        self.builder.position_at_end(merge_bb);
        let phi = self
            .builder
            .build_phi(then_val.get_type(), "tern.phi")
            .unwrap();
        phi.add_incoming(&[(&then_val, then_end), (&else_val, else_end)]);
        let result = phi.as_basic_value();

        match (then_owned, else_owned) {
            (Some((ty, plan)), Some(_)) => {
                // Both branches allocate: ownership moves to the merged
                // value, whichever branch actually ran.
                self.record_owned_native_result_with(result, ty, plan);
            }
            (None, None) => {}
            (Some(_), None) | (None, Some(_)) => {
                // Only one branch allocates; the other is a borrow that must
                // not be freed. Tracking that correctly needs a runtime
                // "owned" bit merged through the phi, the same mechanism
                // `conditionally_owned` already gives function returns, not
                // wired up for ternaries yet, so this mixed case is left
                // untracked (leaked) rather than risk a double free.
            }
        }

        Ok(result)
    }

    /// Emits one ternary arm, at the common arm type when the two arms had to
    /// be unified and at its own type otherwise.
    fn emit_ternary_arm(
        &mut self,
        expr: &Expr,
        arm_ty: Option<&Type>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        match arm_ty {
            Some(ty) => self.emit_expr_as(expr, ty),
            None => self.emit_expr(expr),
        }
    }

    /// Checks for a pending `tyrus:os` error right after a call that may have
    /// set one (`openUrl`/`trash`), and throws an `OsError` built from it if
    /// so.
    fn guard_os_runtime_error(&mut self) -> Result<(), String> {
        self.guard_module_runtime_error("os", "OsError")
    }

    /// Checks for a pending `tyrus:http` error right after a call that may
    /// have set one (`listen`), and throws an `HttpError` built from it.
    pub(super) fn guard_http_runtime_error(&mut self) -> Result<(), String> {
        self.guard_module_runtime_error("http", "HttpError")
    }

    /// Raises the `<Module>Error` a native call left pending, if it left one.
    ///
    /// Mirrors `guard_crypto_runtime_error` in `crypto.rs` (the established
    /// pattern for a native call that fails recoverably instead of aborting),
    /// generalized over the two-field `code`/`message` shape every module
    /// error shares. `module` names the `tyrus_<module>_take_error` symbol and
    /// the IR value prefix; `error_type` is the interface the thrown value is
    /// laid out as.
    fn guard_module_runtime_error(&mut self, module: &str, error_type: &str) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let taken_ty = self
            .context
            .struct_type(&[self.string_abi_type(), self.string_abi_type()], false);
        let taken_slot = self
            .builder
            .build_alloca(taken_ty, &format!("{module}.error.taken"))
            .unwrap();
        self.builder
            .build_store(taken_slot, taken_ty.const_zero())
            .unwrap();
        let take = self.declare_libc_fn(
            &format!("tyrus_{module}_take_error"),
            &[pointer.into()],
            None,
        );
        self.builder
            .build_call(take, &[taken_slot.into()], "")
            .unwrap();
        let code_field = self
            .builder
            .build_struct_gep(
                taken_ty,
                taken_slot,
                0,
                &format!("{module}.error.code_field"),
            )
            .unwrap();
        let code = self
            .builder
            .build_load(
                self.string_abi_type(),
                code_field,
                &format!("{module}.error.code"),
            )
            .unwrap()
            .into_struct_value();
        // An absent error leaves the slot zeroed, so the null string is what
        // says "no error": read from the value's own pointer.
        let failed = self
            .builder
            .build_not(
                self.string_is_null(code)?,
                &format!("{module}.error.present"),
            )
            .map_err(|error| error.to_string())?;

        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| format!("error: {module} call is not inside a function"))?;
        let failure = self
            .context
            .append_basic_block(function, &format!("{module}.error"));
        let success = self
            .context
            .append_basic_block(function, &format!("{module}.ok"));
        self.builder
            .build_conditional_branch(failed, failure, success)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(failure);
        let message_field = self
            .builder
            .build_struct_gep(
                taken_ty,
                taken_slot,
                1,
                &format!("{module}.error.message_field"),
            )
            .unwrap();
        let message = self
            .builder
            .build_load(
                self.string_abi_type(),
                message_field,
                &format!("{module}.error.message"),
            )
            .unwrap();
        let error_type = Type::Named(error_type.to_string());
        let error = self
            .builder
            .build_insert_value(
                self.llvm_type(&error_type).into_struct_type().const_zero(),
                code,
                0,
                &format!("{module}.error.value.code"),
            )
            .map_err(|error| error.to_string())?;
        let error = self
            .builder
            .build_insert_value(error, message, 1, &format!("{module}.error.value.message"))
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
            super::statements::ThrownValue::Coded("OsError"),
            function,
            async_throw,
            self.context.bool_type().const_zero(),
            &error_type,
        )?;

        self.builder.position_at_end(success);
        Ok(())
    }

    fn guard_temporal_runtime_error(&mut self) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let taken_ty = self
            .context
            .struct_type(&[self.string_abi_type(), self.string_abi_type()], false);
        let taken_slot = self
            .builder
            .build_alloca(taken_ty, "temporal.error.taken")
            .unwrap();
        self.builder
            .build_store(taken_slot, taken_ty.const_zero())
            .unwrap();
        let take = self.declare_libc_fn("tyrus_temporal_take_error", &[pointer.into()], None);
        self.builder
            .build_call(take, &[taken_slot.into()], "")
            .unwrap();
        let code_field = self
            .builder
            .build_struct_gep(taken_ty, taken_slot, 0, "temporal.error.code_field")
            .unwrap();
        let code = self
            .builder
            .build_load(self.string_abi_type(), code_field, "temporal.error.code")
            .unwrap()
            .into_struct_value();
        // An absent error leaves the slot zeroed, so the null string is what
        // says "no error": read from the value's own pointer.
        let failed = self
            .builder
            .build_not(self.string_is_null(code)?, "temporal.error.present")
            .map_err(|error| error.to_string())?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "error: temporal call is not inside a function".to_string())?;
        let failure = self.context.append_basic_block(function, "temporal.error");
        let success = self.context.append_basic_block(function, "temporal.ok");
        self.builder
            .build_conditional_branch(failed, failure, success)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(failure);
        let message_field = self
            .builder
            .build_struct_gep(taken_ty, taken_slot, 1, "temporal.error.message_field")
            .unwrap();
        let message = self
            .builder
            .build_load(
                self.string_abi_type(),
                message_field,
                "temporal.error.message",
            )
            .unwrap();
        let error_type = Type::Named("TemporalError".to_string());
        let error = self
            .builder
            .build_insert_value(
                self.llvm_type(&error_type).into_struct_type().const_zero(),
                code,
                0,
                "temporal.error.value.code",
            )
            .map_err(|error| error.to_string())?;
        let error = self
            .builder
            .build_insert_value(error, message, 1, "temporal.error.value.message")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        self.emit_recoverable_runtime_error_cleanups()?;
        self.emit_throw_value_in_async(
            error.into(),
            super::statements::ThrownValue::Coded("TemporalError"),
            function,
            None,
            self.context.bool_type().const_zero(),
            &error_type,
        )?;
        self.builder.position_at_end(success);
        Ok(())
    }

    pub(super) fn emit_regex_field_access(
        &mut self,
        object: &Expr,
        field: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let i64_type = self.context.i64_type();
        let bool_type = self.context.bool_type();
        let i32_type = self.context.i32_type();

        // Compile-time extraction when accessing direct regex literal.
        if let ExprKind::RegexLit { pattern, flags } = object.kind() {
            return match field {
                "source" => Ok(self
                    .const_string_abi(pattern, "regex_source")
                    .into_struct_value()
                    .into()),
                "flags" => Ok(self
                    .const_string_abi(flags, "regex_flags")
                    .into_struct_value()
                    .into()),
                "global" | "sticky" | "unicode" | "hasIndices" => Ok(bool_type.const_zero().into()),
                "ignoreCase" => {
                    let val = if flags.contains('i') { 1 } else { 0 };
                    Ok(bool_type.const_int(val, false).into())
                }
                "multiline" => {
                    let val = if flags.contains('m') { 1 } else { 0 };
                    Ok(bool_type.const_int(val, false).into())
                }
                "dotAll" => {
                    let val = if flags.contains('s') { 1 } else { 0 };
                    Ok(bool_type.const_int(val, false).into())
                }
                "lastIndex" => Ok(i32_type.const_zero().into()),
                _ => Err(format!("unknown regex property `{field}`")),
            };
        }

        // Runtime access for regex variables. A pattern is text, so it is a
        // string value like any other.
        let regex_ptr = self.emit_expr(object)?.into_struct_value();
        match field {
            "source" => {
                let fn_val = self.declare_libc_fn(
                    "tyrus_regex_get_source",
                    &[self.string_abi_type()],
                    Some(self.string_abi_type()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[regex_ptr.into()], "regex_source")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.record_owned_native_result(result, Type::Str);
                Ok(result)
            }
            "flags" => {
                let fn_val = self.declare_libc_fn(
                    "tyrus_regex_get_flags",
                    &[self.string_abi_type()],
                    Some(self.string_abi_type()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[regex_ptr.into()], "regex_flags")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.record_owned_native_result(result, Type::Str);
                Ok(result)
            }
            "global" | "sticky" | "unicode" | "hasIndices" => Ok(bool_type.const_zero().into()),
            "ignoreCase" => {
                let fn_val = self.declare_libc_fn(
                    "tyrus_regex_has_flag",
                    &[self.string_abi_type(), i64_type.into()],
                    Some(i64_type.into()),
                );
                let flag_char = i64_type.const_int(b'i' as u64, false);
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[regex_ptr.into(), flag_char.into()],
                        "regex_ignoreCase",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                let one = i64_type.const_int(1, false);
                let is_true = self
                    .builder
                    .build_int_compare(inkwell::IntPredicate::EQ, result, one, "is_ic")
                    .unwrap();
                Ok(self
                    .builder
                    .build_int_cast(is_true, bool_type, "ic_bool")
                    .unwrap()
                    .into())
            }
            "multiline" => {
                let fn_val = self.declare_libc_fn(
                    "tyrus_regex_has_flag",
                    &[self.string_abi_type(), i64_type.into()],
                    Some(i64_type.into()),
                );
                let flag_char = i64_type.const_int(b'm' as u64, false);
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[regex_ptr.into(), flag_char.into()],
                        "regex_multiline",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                let one = i64_type.const_int(1, false);
                let is_true = self
                    .builder
                    .build_int_compare(inkwell::IntPredicate::EQ, result, one, "is_ml")
                    .unwrap();
                Ok(self
                    .builder
                    .build_int_cast(is_true, bool_type, "ml_bool")
                    .unwrap()
                    .into())
            }
            "dotAll" => {
                let fn_val = self.declare_libc_fn(
                    "tyrus_regex_has_flag",
                    &[self.string_abi_type(), i64_type.into()],
                    Some(i64_type.into()),
                );
                let flag_char = i64_type.const_int(b's' as u64, false);
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[regex_ptr.into(), flag_char.into()],
                        "regex_dotAll",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                let one = i64_type.const_int(1, false);
                let is_true = self
                    .builder
                    .build_int_compare(inkwell::IntPredicate::EQ, result, one, "is_da")
                    .unwrap();
                Ok(self
                    .builder
                    .build_int_cast(is_true, bool_type, "da_bool")
                    .unwrap()
                    .into())
            }
            "lastIndex" => Ok(i32_type.const_zero().into()),
            _ => Err(format!("unknown regex property `{field}`")),
        }
    }

    fn load_var_for_mutation(&self, expr: &Expr) -> Result<(PointerValue<'ctx>, Type), String> {
        match expr.kind() {
            ExprKind::Ident(name) => self
                .load_var(name)
                .ok_or_else(|| format!("internal: `{name}` not in codegen scope")),
            _ => Err("internal: increment/decrement target must be a variable".to_string()),
        }
    }

    /// The address of a place expression, walking field and index accesses down
    /// to the storage slot so a field can be mutated in place. Structs store
    /// their fields inline (nested objects GEP directly); arrays hold a heap
    /// buffer that is loaded before indexing.
    fn emit_place_ptr_object_field(
        &mut self,
        object: &Expr,
        field: &str,
    ) -> Result<(PointerValue<'ctx>, Type), String> {
        let (base_ptr, base_ty) = self.emit_place_ptr(object)?;
        let resolved = transparent_codegen_type(&base_ty).clone();
        let (index, field_ty) = match &resolved {
            Type::Named(name) => {
                let fields = self
                    .interfaces
                    .get(name)
                    .ok_or_else(|| format!("error: unknown type `{name}` for field assignment"))?;
                let index = fields
                    .iter()
                    .position(|candidate| candidate.name == *field)
                    .ok_or_else(|| format!("error: interface `{name}` has no field `{field}`"))?;
                (index, field_storage_type(&fields[index]))
            }
            Type::Object(fields) => {
                let index = self
                    .struct_field_index(&resolved, field)
                    .ok_or_else(|| format!("error: object has no field `{field}`"))?;
                let field_type = fields
                    .iter()
                    .find(|candidate| candidate.name == *field)
                    .map(field_storage_type)
                    .expect("object field index was resolved from the same type");
                (index as usize, field_type)
            }
            other => {
                return Err(format!(
                    "error: cannot assign to field `{field}` of `{other}`"
                ));
            }
        };
        let struct_ty = self.llvm_type(&resolved).into_struct_type();
        let field_ptr = self
            .builder
            .build_struct_gep(struct_ty, base_ptr, index as u32, field)
            .unwrap();
        Ok((field_ptr, field_ty))
    }

    pub(super) fn emit_place_ptr(
        &mut self,
        expr: &Expr,
    ) -> Result<(PointerValue<'ctx>, Type), String> {
        match expr.kind() {
            ExprKind::Ident(name) => self
                .load_var(name)
                .ok_or_else(|| format!("internal: `{name}` not in codegen scope")),
            ExprKind::FieldAccess { object, field } if field == "value" => {
                let object_type = self.expr_type_hint(object).map(|ty| self.resolve_type(&ty));
                if let Some(Type::Apply { name, args }) = object_type {
                    if name == "MutexGuard" && args.len() == 1 {
                        // `guard.value` has no backing struct: it reads and
                        // writes straight through to the storage the guard's
                        // `Mutex<T>` owns, via a runtime accessor rather than
                        // a GEP into a real field. Handling it here, instead
                        // of only in `emit_expr`'s read path, is what lets
                        // both reads and writes (including compound
                        // assignment, which re-evaluates the field as a
                        // place) reach the same storage pointer.
                        let payload_ty = self.resolve_type(&args[0]);
                        let guard = self.emit_expr(object)?.into_pointer_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let storage_fn = self.declare_libc_fn(
                            "tyrus_mutex_guard_storage",
                            &[pointer.into()],
                            Some(pointer.into()),
                        );
                        let storage = self
                            .builder
                            .build_call(storage_fn, &[guard.into()], "mutex.guard.storage")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap()
                            .into_pointer_value();
                        return Ok((storage, payload_ty));
                    }
                    // Only `RwWriteGuard<T>.value` reaches here as a place,
                    // `RwReadGuard<T>.value` is read-only and the type
                    // checker's `field_is_readonly` already rejects any
                    // assignment through it before codegen sees this.
                    if name == "RwWriteGuard" && args.len() == 1 {
                        let payload_ty = self.resolve_type(&args[0]);
                        let guard = self.emit_expr(object)?.into_pointer_value();
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let storage_fn = self.declare_libc_fn(
                            "tyrus_rwlock_write_guard_storage",
                            &[pointer.into()],
                            Some(pointer.into()),
                        );
                        let storage = self
                            .builder
                            .build_call(storage_fn, &[guard.into()], "rwlock.write_guard.storage")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap()
                            .into_pointer_value();
                        return Ok((storage, payload_ty));
                    }
                }
                self.emit_place_ptr_object_field(object, field)
            }
            ExprKind::FieldAccess { object, field } => {
                self.emit_place_ptr_object_field(object, field)
            }
            ExprKind::IndexAccess { object, index } => {
                let (base_ptr, base_ty) = self.emit_place_ptr(object)?;
                let resolved = transparent_codegen_type(&base_ty).clone();
                match &resolved {
                    Type::Array(element) => {
                        let element = element.as_ref().clone();
                        let array = self
                            .builder
                            .build_load(self.llvm_type(&resolved), base_ptr, "array")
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
                        let proved = self.checked_indexes.contains(index.span);
                        let index = self.emit_expr_as(index, &Type::Usize)?.into_int_value();
                        if !proved {
                            self.emit_array_bounds_check(index, length)?;
                        }
                        let element_ptr = unsafe {
                            self.builder
                                .build_gep(
                                    self.llvm_type(&element),
                                    data,
                                    &[index],
                                    "array_index_target",
                                )
                                .unwrap()
                        };
                        Ok((element_ptr, element))
                    }
                    Type::Tuple(elements) => {
                        let ExprKind::IntLit(literal) = index.kind() else {
                            return Err("error: tuple index must be an integer literal".to_string());
                        };
                        let position = usize::try_from(*literal)
                            .map_err(|_| "error: tuple index out of bounds".to_string())?;
                        let element = elements
                            .get(position)
                            .ok_or_else(|| "error: tuple index out of bounds".to_string())?
                            .clone();
                        let struct_ty = self.llvm_type(&resolved).into_struct_type();
                        let element_ptr = self
                            .builder
                            .build_struct_gep(
                                struct_ty,
                                base_ptr,
                                position as u32,
                                "tuple_index_target",
                            )
                            .unwrap();
                        Ok((element_ptr, element))
                    }
                    other => Err(format!("error: cannot index into type `{other}`")),
                }
            }
            _ => Err("error: invalid assignment target".to_string()),
        }
    }

    fn numeric_one(&self, ty: BasicTypeEnum<'ctx>) -> BasicValueEnum<'ctx> {
        match ty {
            BasicTypeEnum::IntType(int_ty) => int_ty.const_int(1, false).into(),
            BasicTypeEnum::FloatType(float_ty) => float_ty.const_float(1.0).into(),
            _ => panic!("numeric_one called on non-numeric type"),
        }
    }
}

fn http_reply_schema_for_status(reply: &Type, status: u16) -> Option<Type> {
    match transparent_codegen_type(reply) {
        Type::Object(fields) => fields
            .iter()
            .find(|field| field.name == status.to_string())
            .map(field_storage_type),
        Type::Named(schema) => Some(Type::Named(schema.clone())),
        other => Some(other.clone()),
    }
}

/// The runtime entry point that parses `callee`'s text at the width `target`
/// asks for, mirroring Rust's `str::parse::<T>()`. Returns `None` when the
/// target is not a width the parser supports (`f128` has no native parse), so
/// the caller falls back to the default `i64?` / `f64?` entry points.
fn parse_runtime_fn(callee: &str, target: &Type) -> Option<&'static str> {
    Some(match (callee, transparent_codegen_type(target)) {
        ("parseInt", Type::I8) => "tyrus_parse_i8",
        ("parseInt", Type::I16) => "tyrus_parse_i16",
        ("parseInt", Type::I32) => "tyrus_parse_i32",
        ("parseInt", Type::I64) => "tyrus_parse_i64",
        ("parseInt", Type::I128) => "tyrus_parse_i128",
        ("parseInt", Type::Isize) => "tyrus_parse_isize",
        ("parseInt", Type::U8) => "tyrus_parse_u8",
        ("parseInt", Type::U16) => "tyrus_parse_u16",
        ("parseInt", Type::U32) => "tyrus_parse_u32",
        ("parseInt", Type::U64) => "tyrus_parse_u64",
        ("parseInt", Type::U128) => "tyrus_parse_u128",
        ("parseInt", Type::Usize) => "tyrus_parse_usize",
        ("parseFloat", Type::F32) => "tyrus_parse_f32_leading",
        ("parseFloat", Type::F64) => "tyrus_parse_f64_leading",
        ("Number", Type::F32) => "tyrus_parse_f32_whole",
        ("Number", Type::F64) => "tyrus_parse_f64_whole",
        ("parseDecimal", Type::Decimal) => "tyrus_parse_decimal",
        _ => return None,
    })
}

/// The narrowest type that holds an integer literal used without an expected
/// type, matching the checker's binding inference. A literal outside `i32`
/// widens instead of silently truncating.
fn int_literal_type(value: i128) -> Type {
    if value >= i128::from(i32::MIN) && value <= i128::from(i32::MAX) {
        Type::I32
    } else if value >= i128::from(i64::MIN) && value <= i128::from(i64::MAX) {
        Type::I64
    } else {
        Type::I128
    }
}
