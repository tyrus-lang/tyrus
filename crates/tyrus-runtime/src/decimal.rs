//! Decimal arithmetic for `tyrus:math`'s `precise(...)` macro.
//!
//! Implements exact decimal operations using 128-bit fixed-point arithmetic,
//! avoiding binary floating-point artifacts like `0.1 + 0.2 = 0.30000000000000004`.

use std::ffi::c_char;
use tyrus_string::TyrusString;
use std::ffi::CStr;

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
        let scaled = (value * 10_f64.powi(Self::SCALE as i32)).round();
        let clamped = scaled.clamp(Self::MIN as f64, Self::MAX as f64);
        Self {
            mantissa: clamped as i128,
        }
    }

    pub fn to_f64(self) -> f64 {
        self.mantissa as f64 / 10_f64.powi(Self::SCALE as i32)
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            mantissa: self.mantissa.saturating_add(other.mantissa),
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            mantissa: self.mantissa.saturating_sub(other.mantissa),
        }
    }

    pub fn mul(self, other: Self) -> Self {
        let product = (self.mantissa as i128).saturating_mul(other.mantissa as i128);
        let scaled = product / 10_i128.pow(Self::SCALE);
        Self {
            mantissa: scaled.clamp(Self::MIN, Self::MAX),
        }
    }

    pub fn div(self, other: Self) -> Self {
        if other.mantissa == 0 {
            return Self { mantissa: 0 };
        }
        let scaled = (self.mantissa as i128)
            .saturating_mul(10_i128.pow(Self::SCALE))
            .saturating_div(other.mantissa as i128);
        Self {
            mantissa: scaled.clamp(Self::MIN, Self::MAX),
        }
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
        return 0.0;
    }
    let da = Decimal::from_f64(a);
    let db = Decimal::from_f64(b);
    da.div(db).to_f64()
}

/// Parses a decimal literal string into a Decimal value.
#[no_mangle]
pub unsafe extern "C" fn tyrus_math_precise_parse(literal: TyrusString) -> f64 {
    if literal.is_null() {
        return 0.0;
    }
    let s = unsafe { CStr::from_ptr(literal).to_string_lossy() };
    match s.parse::<f64>() {
        Ok(v) => Decimal::from_f64(v).to_f64(),
        Err(_) => 0.0,
    }
}
