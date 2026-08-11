//! Decimal arithmetic for `tyrus:math`'s `precise(...)` macro.
//!
//! Implements exact decimal operations using 128-bit fixed-point arithmetic,
//! avoiding binary floating-point artifacts like `0.1 + 0.2 = 0.30000000000000004`.

use std::ffi::c_char;
use std::ffi::CStr;

fn decimal_overflow() -> ! {
    unsafe { crate::tyrus_panic(c"precise: decimal result is out of range".as_ptr()) }
}

fn invalid_decimal_input() -> ! {
    unsafe { crate::tyrus_panic(c"precise: decimal input must be finite".as_ptr()) }
}

/// 128-bit signed decimal value: value = mantissa / 10^18
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    pub mantissa: i128,
}

impl Decimal {
    pub const SCALE: u32 = 18;
    pub const MAX: i128 = i128::MAX / 10;
    pub const MIN: i128 = i128::MIN / 10;

    pub fn from_f64(value: f64) -> Self {
        if !value.is_finite() {
            invalid_decimal_input();
        }
        let scaled = (value * 10_f64.powi(Self::SCALE as i32)).round();
        if !scaled.is_finite() || scaled < Self::MIN as f64 || scaled > Self::MAX as f64 {
            decimal_overflow();
        }
        Self {
            mantissa: scaled as i128,
        }
    }

    pub fn to_f64(self) -> f64 {
        self.mantissa as f64 / 10_f64.powi(Self::SCALE as i32)
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            mantissa: self
                .mantissa
                .checked_add(other.mantissa)
                .unwrap_or_else(|| decimal_overflow()),
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            mantissa: self
                .mantissa
                .checked_sub(other.mantissa)
                .unwrap_or_else(|| decimal_overflow()),
        }
    }

    pub fn mul(self, other: Self) -> Self {
        let product = self
            .mantissa
            .checked_mul(other.mantissa)
            .unwrap_or_else(|| decimal_overflow());
        let scaled = product / 10_i128.pow(Self::SCALE);
        Self { mantissa: scaled }
    }

    pub fn div(self, other: Self) -> Self {
        if other.mantissa == 0 {
            unsafe { crate::tyrus_panic(c"precise: division by zero".as_ptr()) }
        }
        let scaled = self
            .mantissa
            .checked_mul(10_i128.pow(Self::SCALE))
            .unwrap_or_else(|| decimal_overflow())
            / other.mantissa;
        Self { mantissa: scaled }
    }
}

/// Performs a precise addition of two f64 values using decimal arithmetic.
#[no_mangle]
pub extern "C" fn tyrus_math_precise_add(a: f64, b: f64) -> f64 {
    let da = Decimal::from_f64(a);
    let db = Decimal::from_f64(b);
    da.add(db).to_f64()
}

/// Performs a precise subtraction of two f64 values using decimal arithmetic.
#[no_mangle]
pub extern "C" fn tyrus_math_precise_sub(a: f64, b: f64) -> f64 {
    let da = Decimal::from_f64(a);
    let db = Decimal::from_f64(b);
    da.sub(db).to_f64()
}

/// Performs a precise multiplication of two f64 values using decimal arithmetic.
#[no_mangle]
pub extern "C" fn tyrus_math_precise_mul(a: f64, b: f64) -> f64 {
    let da = Decimal::from_f64(a);
    let db = Decimal::from_f64(b);
    da.mul(db).to_f64()
}

/// Performs a precise division of two f64 values using decimal arithmetic.
#[no_mangle]
pub extern "C" fn tyrus_math_precise_div(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        unsafe { crate::tyrus_panic(c"precise: division by zero".as_ptr()) }
    }
    let da = Decimal::from_f64(a);
    let db = Decimal::from_f64(b);
    da.div(db).to_f64()
}

/// Performs decimal exponentiation with a non-negative integer exponent.
#[no_mangle]
pub extern "C" fn tyrus_math_precise_pow(base: f64, exponent: f64) -> f64 {
    if !exponent.is_finite()
        || exponent < 0.0
        || exponent.fract() != 0.0
        || exponent > u32::MAX as f64
    {
        unsafe { crate::tyrus_panic(c"precise: exponent must be a non-negative integer".as_ptr()) }
    }
    let mut exponent = exponent as u32;
    let mut factor = Decimal::from_f64(base);
    let mut result = Decimal::from_f64(1.0);
    while exponent != 0 {
        if exponent & 1 != 0 {
            result = result.mul(factor);
        }
        exponent >>= 1;
        if exponent != 0 {
            factor = factor.mul(factor);
        }
    }
    result.to_f64()
}

/// Parses a decimal literal string into a Decimal value.
#[no_mangle]
pub unsafe extern "C" fn tyrus_math_precise_parse(literal: *const c_char) -> f64 {
    if literal.is_null() {
        return 0.0;
    }
    let s = unsafe { CStr::from_ptr(literal).to_string_lossy() };
    match s.parse::<f64>() {
        Ok(v) => Decimal::from_f64(v).to_f64(),
        Err(_) => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_helpers_avoid_binary_addition_artifacts() {
        assert_eq!(tyrus_math_precise_add(0.1, 0.2), 0.3);
        assert_eq!(tyrus_math_precise_sub(0.3, 0.1), 0.2);
        assert_eq!(tyrus_math_precise_mul(0.1, 0.2), 0.02);
        assert_eq!(tyrus_math_precise_div(0.3, 0.1), 3.0);
        assert_eq!(tyrus_math_precise_pow(5.0, 3.0), 125.0);
    }
}
