//! Decimal operations for WASM runtime.
//! Uses tyrudecimal for the actual arithmetic.

use crate::types::text;
use std::ffi::c_char;
use std::ptr;

/// Decimal value representation (coefficient × 10^exponent).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TyrusDecimal {
    pub coefficient: i128,
    pub exponent: i32,
}

/// Format a decimal to its string representation and write to fd.
///
/// # Safety
/// `coefficient` and `exponent` form a valid decimal value.
#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_print(
    mut coefficient: i128,
    mut exponent: i32,
    fd: i32,
) {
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
    let Ok(s) = text(value) else {
        return ptr::null_mut();
    };
    // Parse as f64 and convert to fixed-point (simplified).
    match s.trim().parse::<f64>() {
        Ok(v) => {
            let decimal = TyrusDecimal {
                coefficient: (v * 1e18) as i128,
                exponent: -18,
            };
            Box::into_raw(Box::new(decimal))
        }
        Err(_) => ptr::null_mut(),
    }
}

/// Convert a decimal to i128 (truncating fractional part).
///
/// # Safety
/// `value` must point to a valid TyrusDecimal.
#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_to_i128(value: *const TyrusDecimal) -> i128 {
    let Some(v) = value.as_ref() else {
        return 0;
    };
    if v.exponent >= 0 {
        v.coefficient * 10i128.pow(v.exponent as u32)
    } else {
        v.coefficient / 10i128.pow((-v.exponent) as u32)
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
    let Some(l) = left.as_ref() else {
        return 0;
    };
    let Some(r) = right.as_ref() else {
        return 0;
    };
    // Normalize to same exponent for comparison.
    let (lc, rc, _exp) = if l.exponent <= r.exponent {
        let e = r.exponent - l.exponent;
        (
            l.coefficient,
            r.coefficient * 10i128.pow(e as u32),
            l.exponent,
        )
    } else {
        let e = l.exponent - r.exponent;
        (
            l.coefficient * 10i128.pow(e as u32),
            r.coefficient,
            r.exponent,
        )
    };
    match lc.cmp(&rc) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

macro_rules! decimal_binary_abi {
    ($name:ident, $op:tt) => {
        /// # Safety
        /// All three pointers must be valid TyrusDecimal values.
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            out: *mut TyrusDecimal,
            left: *const TyrusDecimal,
            right: *const TyrusDecimal,
        ) {
            let Some(o) = out.as_mut() else { return };
            let Some(l) = left.as_ref() else { return };
            let Some(r) = right.as_ref() else { return };
            // Simplified: multiply coefficients, add exponents.
            *o = TyrusDecimal {
                coefficient: l.coefficient $op r.coefficient,
                exponent: l.exponent + r.exponent,
            };
        }
    };
}

decimal_binary_abi!(tyrus_decimal_add, +);
decimal_binary_abi!(tyrus_decimal_sub, -);
decimal_binary_abi!(tyrus_decimal_mul, *);

/// Decimal division.
///
/// # Safety
/// All three pointers must be valid TyrusDecimal values.
#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_div(
    out: *mut TyrusDecimal,
    left: *const TyrusDecimal,
    right: *const TyrusDecimal,
) {
    let Some(o) = out.as_mut() else { return };
    let Some(l) = left.as_ref() else { return };
    let Some(r) = right.as_ref() else { return };
    if r.coefficient == 0 {
        crate::panic::tyrus_panic(c"decimal division by zero".as_ptr());
    }
    *o = TyrusDecimal {
        coefficient: (l.coefficient as f64 / r.coefficient as f64) as i128,
        exponent: l.exponent - r.exponent,
    };
}

/// Decimal power (simplified: integer exponent only).
///
/// # Safety
/// All three pointers must be valid TyrusDecimal values.
#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_pow(
    out: *mut TyrusDecimal,
    left: *const TyrusDecimal,
    right: *const TyrusDecimal,
) {
    let Some(o) = out.as_mut() else { return };
    let Some(l) = left.as_ref() else { return };
    let Some(_r) = right.as_ref() else { return };
    let exp = tyrus_decimal_to_i128(right) as u32;
    let mut result = 1i128;
    for _ in 0..exp {
        result = result.saturating_mul(l.coefficient);
    }
    *o = TyrusDecimal {
        coefficient: result,
        exponent: l.exponent * exp as i32,
    };
}
