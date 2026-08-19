//! Decimal operations for WASM runtime.
//! Uses tyrus-decimal for the actual arithmetic (add/sub/mul/div/pow), which
//! performs correct exponent alignment and exact integer-scale division
//! instead of lossy floating-point round-trips. This mirrors the ABI and
//! error-handling pattern of `crates/tyrus-runtime/src/decimal.rs`.

use std::ffi::c_char;
use std::ptr;
use tyrus_decimal::{Decimal as CoreDecimal, DecimalError};

/// Decimal value representation (coefficient × 10^exponent).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TyrusDecimal {
    pub coefficient: i128,
    pub exponent: i32,
}

impl From<TyrusDecimal> for CoreDecimal {
    fn from(value: TyrusDecimal) -> Self {
        Self {
            coefficient: value.coefficient,
            exponent: value.exponent,
        }
    }
}

impl From<CoreDecimal> for TyrusDecimal {
    fn from(value: CoreDecimal) -> Self {
        Self {
            coefficient: value.coefficient,
            exponent: value.exponent,
        }
    }
}

fn decimal_value_overflow() -> ! {
    unsafe { crate::panic::tyrus_panic(c"decimal result is out of range".as_ptr()) }
}

fn decimal_division_by_zero() -> ! {
    unsafe { crate::panic::tyrus_panic(c"decimal division by zero".as_ptr()) }
}

fn decimal_exponent_must_be_a_non_negative_integer() -> ! {
    unsafe {
        crate::panic::tyrus_panic(c"decimal exponent must be a non-negative integer".as_ptr())
    }
}

fn decimal_has_fractional_component() -> ! {
    unsafe { crate::panic::tyrus_panic(c"decimal value has a fractional component".as_ptr()) }
}

fn guard_decimal_result(value: Result<CoreDecimal, DecimalError>) -> TyrusDecimal {
    match value {
        Ok(value) => value.into(),
        Err(DecimalError::DivisionByZero) => decimal_division_by_zero(),
        Err(DecimalError::InvalidExponent) => decimal_exponent_must_be_a_non_negative_integer(),
        Err(DecimalError::FractionalComponent) => decimal_has_fractional_component(),
        Err(DecimalError::OutOfRange) => decimal_value_overflow(),
    }
}

unsafe fn decimal_operands<'a>(
    out: *mut TyrusDecimal,
    left: *const TyrusDecimal,
    right: *const TyrusDecimal,
) -> (&'a mut TyrusDecimal, CoreDecimal, CoreDecimal) {
    let (Some(out), Some(left), Some(right)) =
        (unsafe { out.as_mut() }, unsafe { left.as_ref() }, unsafe {
            right.as_ref()
        })
    else {
        decimal_value_overflow();
    };
    (out, (*left).into(), (*right).into())
}

/// Format a decimal to its string representation and write to fd.
///
/// # Safety
/// `coefficient` and `exponent` form a valid decimal value.
#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_print(mut coefficient: i128, mut exponent: i32, fd: i32) {
    use crate::stubs::OutputTarget;

    let mut sink = if fd == 2 {
        OutputTarget::Stderr
    } else {
        OutputTarget::Stdout
    };

    if coefficient == 0 {
        sink.write_bytes(b"0");
        return;
    }
    while coefficient % 10 == 0 {
        coefficient /= 10;
        exponent = exponent.saturating_add(1);
    }
    if coefficient < 0 {
        sink.write_bytes(b"-");
    }
    let mut reversed = [0_u8; 40];
    let mut value = coefficient.unsigned_abs();
    let mut digits = 0;
    while value != 0 {
        reversed[digits] = b'0' + (value % 10) as u8;
        value /= 10;
        digits += 1;
    }
    let mut text_buf = [0_u8; 40];
    for index in 0..digits {
        text_buf[index] = reversed[digits - index - 1];
    }
    if exponent >= 0 {
        sink.write_bytes(&text_buf[..digits]);
        for _ in 0..exponent {
            sink.write_bytes(b"0");
        }
        return;
    }
    let scale = -(i64::from(exponent));
    if scale >= digits as i64 {
        sink.write_bytes(b"0.");
        for _ in 0..((scale as usize).saturating_sub(digits)) {
            sink.write_bytes(b"0");
        }
        sink.write_bytes(&text_buf[..digits]);
    } else {
        let int_end = digits - scale as usize;
        sink.write_bytes(&text_buf[..int_end]);
        sink.write_bytes(b".");
        sink.write_bytes(&text_buf[int_end..]);
    }
}

/// Parse a string as a decimal. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_decimal(value: *const c_char) -> *mut TyrusDecimal {
    let Ok(s) = crate::types::text(value) else {
        return ptr::null_mut();
    };
    // Parse as an exact decimal (no lossy float round-trip).
    match CoreDecimal::parse(s.trim()) {
        Some(v) => Box::into_raw(Box::new(v.into())),
        None => ptr::null_mut(),
    }
}

/// Convert a decimal to i128. Panics on a fractional component or overflow.
///
/// # Safety
/// `value` must point to a valid TyrusDecimal.
#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_to_i128(value: *const TyrusDecimal) -> i128 {
    let Some(value) = (unsafe { value.as_ref() }) else {
        decimal_value_overflow();
    };
    match CoreDecimal::from(*value).to_i128_exact() {
        Ok(value) => value,
        Err(DecimalError::FractionalComponent) => decimal_has_fractional_component(),
        Err(_) => decimal_value_overflow(),
    }
}

/// Compare two decimals. Returns -1, 0, or 1.
///
/// # Safety
/// Both pointers must point to valid TyrusDecimal values.
#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_compare(
    left: *const TyrusDecimal,
    right: *const TyrusDecimal,
) -> i32 {
    let Some(l) = (unsafe { left.as_ref() }) else {
        return 0;
    };
    let Some(r) = (unsafe { right.as_ref() }) else {
        return 0;
    };
    match CoreDecimal::from(*l).compare(CoreDecimal::from(*r)) {
        Ok(std::cmp::Ordering::Less) => -1,
        Ok(std::cmp::Ordering::Equal) => 0,
        Ok(std::cmp::Ordering::Greater) => 1,
        Err(_) => decimal_value_overflow(),
    }
}

macro_rules! decimal_binary_abi {
    ($name:ident, $operation:ident) => {
        /// # Safety
        /// All three pointers must be valid TyrusDecimal values.
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            out: *mut TyrusDecimal,
            left: *const TyrusDecimal,
            right: *const TyrusDecimal,
        ) {
            let (out, left, right) = unsafe { decimal_operands(out, left, right) };
            *out = guard_decimal_result(left.$operation(right));
        }
    };
}

decimal_binary_abi!(tyrus_decimal_add, add);
decimal_binary_abi!(tyrus_decimal_sub, sub);
decimal_binary_abi!(tyrus_decimal_mul, mul);
decimal_binary_abi!(tyrus_decimal_div, div);
decimal_binary_abi!(tyrus_decimal_pow, pow);
