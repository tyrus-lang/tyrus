//! Decimal arithmetic for `tyrus:math`'s `precise(...)` macro.
//!
//! Implements exact decimal operations using 128-bit fixed-point arithmetic,
//! avoiding binary floating-point artifacts like `0.1 + 0.2 = 0.30000000000000004`.

use std::ffi::c_char;
use std::ffi::CStr;

fn write_decimal_bytes(fd: libc::c_int, mut bytes: &[u8]) {
    while !bytes.is_empty() {
        let written = unsafe { libc::write(fd, bytes.as_ptr().cast(), bytes.len()) };
        if written <= 0 {
            return;
        }
        bytes = &bytes[written as usize..];
    }
}

fn write_decimal_zeros(fd: libc::c_int, mut count: usize) {
    const ZEROS: [u8; 64] = [b'0'; 64];
    while count != 0 {
        let chunk = count.min(ZEROS.len());
        write_decimal_bytes(fd, &ZEROS[..chunk]);
        count -= chunk;
    }
}

/// Prints a decimal value represented as `coefficient × 10^exponent` directly
/// to a file descriptor. It deliberately does not allocate or expose a
/// language `string`: console and print write the native UTF-8 bytes.
#[no_mangle]
pub extern "C" fn tyrus_decimal_print(mut coefficient: i128, mut exponent: i32, fd: libc::c_int) {
    if coefficient == 0 {
        write_decimal_bytes(fd, b"0");
        return;
    }
    while coefficient % 10 == 0 {
        coefficient /= 10;
        exponent = exponent.saturating_add(1);
    }
    if coefficient < 0 {
        write_decimal_bytes(fd, b"-");
    }
    let mut reversed = [0_u8; 40];
    let mut value = coefficient.unsigned_abs();
    let mut digits = 0;
    while value != 0 {
        reversed[digits] = b'0' + (value % 10) as u8;
        value /= 10;
        digits += 1;
    }
    let mut text = [0_u8; 40];
    for index in 0..digits {
        text[index] = reversed[digits - index - 1];
    }
    if exponent >= 0 {
        write_decimal_bytes(fd, &text[..digits]);
        write_decimal_zeros(fd, exponent as usize);
        return;
    }
    let scale = -(i64::from(exponent));
    if scale >= digits as i64 {
        write_decimal_bytes(fd, b"0.");
        write_decimal_zeros(fd, (scale as usize).saturating_sub(digits));
        write_decimal_bytes(fd, &text[..digits]);
    } else {
        let point = digits - scale as usize;
        write_decimal_bytes(fd, &text[..point]);
        write_decimal_bytes(fd, b".");
        write_decimal_bytes(fd, &text[point..digits]);
    }
}

fn decimal_overflow() -> ! {
    unsafe { crate::tyrus_panic(c"precise: decimal result is out of range".as_ptr()) }
}

fn decimal_value_overflow() -> ! {
    unsafe { crate::tyrus_panic(c"decimal result is out of range".as_ptr()) }
}

fn decimal_division_by_zero() -> ! {
    unsafe { crate::tyrus_panic(c"decimal division by zero".as_ptr()) }
}

fn decimal_exponent_must_be_a_non_negative_integer() -> ! {
    unsafe { crate::tyrus_panic(c"decimal exponent must be a non-negative integer".as_ptr()) }
}

fn decimal_has_fractional_component() -> ! {
    unsafe { crate::tyrus_panic(c"decimal value has a fractional component".as_ptr()) }
}

/// The by-value storage of the language `decimal` type. Arithmetic crosses the
/// native ABI through pointers, avoiding platform-dependent struct-return ABI.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TyrusDecimal {
    pub coefficient: i128,
    pub exponent: i32,
}

/// Fixed four-limb unsigned integer used only while multiplying two decimal
/// coefficients. A valid coefficient has at most 34 decimal digits, so its
/// product has at most 68 digits and always fits in 256 bits.
#[derive(Clone, Copy)]
struct U256 {
    limbs: [u64; 4],
}

impl U256 {
    fn multiply(left: u128, right: u128) -> Self {
        let left = [left as u64, (left >> 64) as u64];
        let right = [right as u64, (right >> 64) as u64];
        let mut result = Self { limbs: [0; 4] };
        for (left_index, left_limb) in left.into_iter().enumerate() {
            let mut carry = 0_u128;
            for (right_index, right_limb) in right.into_iter().enumerate() {
                let index = left_index + right_index;
                let product = u128::from(result.limbs[index])
                    + u128::from(left_limb) * u128::from(right_limb)
                    + carry;
                result.limbs[index] = product as u64;
                carry = product >> 64;
            }
            let mut index = left_index + 2;
            while carry != 0 {
                let sum = u128::from(result.limbs[index]) + carry;
                result.limbs[index] = sum as u64;
                carry = sum >> 64;
                index += 1;
            }
        }
        result
    }

    fn divide_by_ten(&mut self) -> u8 {
        let mut remainder = 0_u128;
        for limb in self.limbs.iter_mut().rev() {
            let dividend = (remainder << 64) | u128::from(*limb);
            *limb = (dividend / 10) as u64;
            remainder = dividend % 10;
        }
        remainder as u8
    }

    fn increment(&mut self) {
        for limb in &mut self.limbs {
            let (next, overflow) = limb.overflowing_add(1);
            *limb = next;
            if !overflow {
                return;
            }
        }
        decimal_value_overflow();
    }

    fn decimal_digits(self) -> u32 {
        let mut value = self;
        let mut digits = 1;
        while value.limbs != [0, 0, 0, 0] {
            value.divide_by_ten();
            if value.limbs != [0, 0, 0, 0] {
                digits += 1;
            }
        }
        digits
    }

    fn is_odd(self) -> bool {
        self.limbs[0] & 1 != 0
    }

    fn to_u128(self) -> u128 {
        if self.limbs[2] != 0 || self.limbs[3] != 0 {
            decimal_value_overflow();
        }
        u128::from(self.limbs[0]) | (u128::from(self.limbs[1]) << 64)
    }
}

impl TyrusDecimal {
    const MAX_SIGNIFICANT_DIGITS: u32 = 34;
    const MIN_EXPONENT: i32 = -6_176;
    const MAX_ADJUSTED_EXPONENT: i32 = 6_144;

    fn normalized(mut self) -> Self {
        if self.coefficient == 0 {
            return Self {
                coefficient: 0,
                exponent: 0,
            };
        }
        while self.coefficient % 10 == 0 {
            self.coefficient /= 10;
            self.exponent = self
                .exponent
                .checked_add(1)
                .unwrap_or_else(|| decimal_value_overflow());
        }
        self.validate_range()
    }

    fn validate_range(self) -> Self {
        if !self.is_in_range() {
            decimal_value_overflow();
        }
        self
    }

    fn is_in_range(self) -> bool {
        if self.coefficient == 0 {
            return true;
        }
        let digits = self.coefficient.unsigned_abs().ilog10() + 1;
        self.exponent >= Self::MIN_EXPONENT
            && digits <= Self::MAX_SIGNIFICANT_DIGITS
            && self
                .exponent
                .checked_add(digits as i32 - 1)
                .is_some_and(|exponent| exponent <= Self::MAX_ADJUSTED_EXPONENT)
    }

    pub(crate) fn json_number_text(self) -> String {
        let value = self.normalized();
        if value.coefficient == 0 {
            return "0".to_string();
        }
        if value.exponent == 0 {
            return value.coefficient.to_string();
        }
        format!("{}e{}", value.coefficient, value.exponent)
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.is_empty() {
            return None;
        }
        let (negative, significand) = match bytes[0] {
            b'+' => (false, &text[1..]),
            b'-' => (true, &text[1..]),
            _ => (false, text),
        };
        if significand.is_empty() {
            return None;
        }
        let exponent_index = significand
            .as_bytes()
            .iter()
            .position(|byte| matches!(byte, b'e' | b'E'));
        let (significand, exponent) = match exponent_index {
            Some(index) => (
                &significand[..index],
                parse_decimal_exponent(&significand[index + 1..])?,
            ),
            None => (significand, 0),
        };
        if significand.is_empty()
            || significand
                .as_bytes()
                .iter()
                .filter(|byte| matches!(byte, b'e' | b'E'))
                .count()
                != 0
        {
            return None;
        }

        let bytes = significand.as_bytes();
        let mut coefficient = 0i128;
        let mut pending_zeros = 0i32;
        let mut significant_digits = 0u32;
        let mut fractional_digits = 0i32;
        let mut seen_digit = false;
        let mut seen_point = false;
        let mut seen_nonzero = false;
        let mut digits_before_point = 0u32;
        let mut digits_after_point = 0u32;

        for (index, byte) in bytes.iter().copied().enumerate() {
            match byte {
                b'.' if !seen_point => seen_point = true,
                b'0'..=b'9' => {
                    seen_digit = true;
                    if seen_point {
                        fractional_digits = fractional_digits.checked_add(1)?;
                        digits_after_point = digits_after_point.checked_add(1)?;
                    } else {
                        digits_before_point = digits_before_point.checked_add(1)?;
                    }
                    let digit = i128::from(byte - b'0');
                    if !seen_nonzero && digit == 0 {
                        continue;
                    }
                    if digit == 0 {
                        pending_zeros = pending_zeros.checked_add(1)?;
                        continue;
                    }
                    for _ in 0..pending_zeros {
                        significant_digits = significant_digits.checked_add(1)?;
                        if significant_digits > Self::MAX_SIGNIFICANT_DIGITS {
                            return None;
                        }
                        coefficient = coefficient.checked_mul(10)?;
                    }
                    pending_zeros = 0;
                    significant_digits = significant_digits.checked_add(1)?;
                    if significant_digits > Self::MAX_SIGNIFICANT_DIGITS {
                        return None;
                    }
                    coefficient = coefficient.checked_mul(10)?.checked_add(digit)?;
                    seen_nonzero = true;
                }
                b'_' if index > 0
                    && index + 1 < bytes.len()
                    && bytes[index - 1].is_ascii_digit()
                    && bytes[index + 1].is_ascii_digit() => {}
                _ => return None,
            }
        }
        if !seen_digit || (seen_point && (digits_before_point == 0 || digits_after_point == 0)) {
            return None;
        }
        if !seen_nonzero {
            return Some(Self {
                coefficient: 0,
                exponent: 0,
            });
        }
        let exponent = exponent
            .checked_sub(fractional_digits)?
            .checked_add(pending_zeros)?;
        let coefficient = if negative { -coefficient } else { coefficient };
        let value = Self {
            coefficient,
            exponent,
        };
        value.is_in_range().then_some(value)
    }

    fn rounded_to_precision(mut self) -> Self {
        if self.coefficient == 0 {
            return Self {
                coefficient: 0,
                exponent: 0,
            };
        }
        let mut digits = self.coefficient.unsigned_abs().ilog10() + 1;
        while digits > Self::MAX_SIGNIFICANT_DIGITS {
            let remainder = self.coefficient % 10;
            self.coefficient /= 10;
            let should_round = remainder.unsigned_abs() > 5
                || (remainder.unsigned_abs() == 5 && self.coefficient % 2 != 0);
            if should_round {
                self.coefficient = self
                    .coefficient
                    .checked_add(if remainder.is_negative() { -1 } else { 1 })
                    .unwrap_or_else(|| decimal_value_overflow());
            }
            self.exponent = self
                .exponent
                .checked_add(1)
                .unwrap_or_else(|| decimal_value_overflow());
            digits = self.coefficient.unsigned_abs().ilog10() + 1;
        }
        self.normalized()
    }

    fn scale_by_power_of_ten(coefficient: i128, power: u32) -> i128 {
        if power > 38 {
            decimal_value_overflow();
        }
        coefficient
            .checked_mul(10_i128.pow(power))
            .unwrap_or_else(|| decimal_value_overflow())
    }

    fn add(self, other: Self) -> Self {
        let exponent = self.exponent.min(other.exponent);
        let left_power = self
            .exponent
            .checked_sub(exponent)
            .unwrap_or_else(|| decimal_value_overflow());
        let right_power = other
            .exponent
            .checked_sub(exponent)
            .unwrap_or_else(|| decimal_value_overflow());
        let left = Self::scale_by_power_of_ten(self.coefficient, left_power as u32);
        let right = Self::scale_by_power_of_ten(other.coefficient, right_power as u32);
        Self {
            coefficient: left
                .checked_add(right)
                .unwrap_or_else(|| decimal_value_overflow()),
            exponent,
        }
        .rounded_to_precision()
    }

    fn sub(self, other: Self) -> Self {
        self.add(Self {
            coefficient: other
                .coefficient
                .checked_neg()
                .unwrap_or_else(|| decimal_value_overflow()),
            exponent: other.exponent,
        })
    }

    fn mul(self, other: Self) -> Self {
        if self.coefficient == 0 || other.coefficient == 0 {
            return Self {
                coefficient: 0,
                exponent: 0,
            };
        }
        let negative = (self.coefficient < 0) != (other.coefficient < 0);
        let mut coefficient = U256::multiply(
            self.coefficient.unsigned_abs(),
            other.coefficient.unsigned_abs(),
        );
        let mut exponent = self
            .exponent
            .checked_add(other.exponent)
            .unwrap_or_else(|| decimal_value_overflow());
        let mut discarded_nonzero = false;
        let mut leading_discarded = 0;
        while coefficient.decimal_digits() > Self::MAX_SIGNIFICANT_DIGITS {
            let discarded = coefficient.divide_by_ten();
            discarded_nonzero |= leading_discarded != 0;
            leading_discarded = discarded;
            exponent = exponent
                .checked_add(1)
                .unwrap_or_else(|| decimal_value_overflow());
        }
        if leading_discarded > 5
            || (leading_discarded == 5 && (discarded_nonzero || coefficient.is_odd()))
        {
            coefficient.increment();
            if coefficient.decimal_digits() > Self::MAX_SIGNIFICANT_DIGITS {
                debug_assert_eq!(coefficient.divide_by_ten(), 0);
                exponent = exponent
                    .checked_add(1)
                    .unwrap_or_else(|| decimal_value_overflow());
            }
        }
        let coefficient =
            i128::try_from(coefficient.to_u128()).unwrap_or_else(|_| decimal_value_overflow());
        Self {
            coefficient: if negative { -coefficient } else { coefficient },
            exponent,
        }
        .normalized()
    }

    fn div(self, other: Self) -> Self {
        if other.coefficient == 0 {
            decimal_division_by_zero();
        }

        let negative = (self.coefficient < 0) != (other.coefficient < 0);
        let numerator = self.coefficient.unsigned_abs();
        let denominator = other.coefficient.unsigned_abs();
        let mut coefficient = numerator / denominator;
        let mut remainder = numerator % denominator;
        let mut fractional_digits = 0u32;

        while remainder != 0 && decimal_digits(coefficient) < Self::MAX_SIGNIFICANT_DIGITS + 1 {
            remainder = remainder
                .checked_mul(10)
                .unwrap_or_else(|| decimal_value_overflow());
            let digit = remainder / denominator;
            remainder %= denominator;
            coefficient = coefficient
                .checked_mul(10)
                .and_then(|value| value.checked_add(digit))
                .unwrap_or_else(|| decimal_value_overflow());
            fractional_digits += 1;
        }

        let mut exponent = self
            .exponent
            .checked_sub(other.exponent)
            .and_then(|value| value.checked_sub(fractional_digits as i32))
            .unwrap_or_else(|| decimal_value_overflow());

        if decimal_digits(coefficient) > Self::MAX_SIGNIFICANT_DIGITS {
            let discarded = coefficient % 10;
            coefficient /= 10;
            if discarded > 5 || (discarded == 5 && (remainder != 0 || coefficient % 2 != 0)) {
                coefficient = coefficient
                    .checked_add(1)
                    .unwrap_or_else(|| decimal_value_overflow());
            }
            exponent = exponent
                .checked_add(1)
                .unwrap_or_else(|| decimal_value_overflow());
        }

        let coefficient = i128::try_from(coefficient).unwrap_or_else(|_| decimal_value_overflow());
        Self {
            coefficient: if negative { -coefficient } else { coefficient },
            exponent,
        }
        .normalized()
    }

    fn pow(self, exponent: Self) -> Self {
        let exponent = exponent.normalized();
        if exponent.coefficient < 0 || exponent.exponent < 0 || exponent.exponent > 38 {
            decimal_exponent_must_be_a_non_negative_integer();
        }
        let power = exponent
            .coefficient
            .checked_mul(10_i128.pow(exponent.exponent as u32))
            .unwrap_or_else(|| decimal_exponent_must_be_a_non_negative_integer());
        let mut power = u32::try_from(power)
            .unwrap_or_else(|_| decimal_exponent_must_be_a_non_negative_integer());
        let mut result = Self {
            coefficient: 1,
            exponent: 0,
        };
        let mut base = self;

        while power != 0 {
            if power & 1 == 1 {
                result = result.mul(base);
            }
            power >>= 1;
            if power != 0 {
                base = base.mul(base);
            }
        }
        result
    }

    fn to_i128_exact(self) -> i128 {
        let value = self.normalized();
        if value.coefficient == 0 {
            return 0;
        }
        if value.exponent >= 0 {
            let power = u32::try_from(value.exponent).unwrap_or_else(|_| decimal_value_overflow());
            if power > 38 {
                decimal_value_overflow();
            }
            return value
                .coefficient
                .checked_mul(10_i128.pow(power))
                .unwrap_or_else(|| decimal_value_overflow());
        }
        let power = value.exponent.unsigned_abs();
        if power > 38 {
            decimal_has_fractional_component();
        }
        let divisor = 10_i128.pow(power);
        if value.coefficient % divisor != 0 {
            decimal_has_fractional_component();
        }
        value.coefficient / divisor
    }

    fn compare(self, other: Self) -> std::cmp::Ordering {
        let left = self.normalized();
        let right = other.normalized();
        if left.coefficient < 0 && right.coefficient >= 0 {
            return std::cmp::Ordering::Less;
        }
        if left.coefficient >= 0 && right.coefficient < 0 {
            return std::cmp::Ordering::Greater;
        }
        let left_digits = if left.coefficient == 0 {
            1
        } else {
            left.coefficient.unsigned_abs().ilog10() + 1
        };
        let right_digits = if right.coefficient == 0 {
            1
        } else {
            right.coefficient.unsigned_abs().ilog10() + 1
        };
        let left_magnitude = i64::from(left.exponent) + i64::from(left_digits);
        let right_magnitude = i64::from(right.exponent) + i64::from(right_digits);
        if left_magnitude != right_magnitude {
            let ordering = left_magnitude.cmp(&right_magnitude);
            return if left.coefficient < 0 {
                ordering.reverse()
            } else {
                ordering
            };
        }
        let exponent = left.exponent.min(right.exponent);
        let left_power = left
            .exponent
            .checked_sub(exponent)
            .unwrap_or_else(|| decimal_value_overflow());
        let right_power = right
            .exponent
            .checked_sub(exponent)
            .unwrap_or_else(|| decimal_value_overflow());
        let left_coefficient = Self::scale_by_power_of_ten(left.coefficient, left_power as u32);
        let right_coefficient = Self::scale_by_power_of_ten(right.coefficient, right_power as u32);
        left_coefficient.cmp(&right_coefficient)
    }
}

fn parse_decimal_exponent(text: &str) -> Option<i32> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let (negative, digits) = match bytes[0] {
        b'+' => (false, &text[1..]),
        b'-' => (true, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty() {
        return None;
    }
    let bytes = digits.as_bytes();
    let mut value = 0i32;
    for (index, byte) in bytes.iter().copied().enumerate() {
        match byte {
            b'0'..=b'9' => value = value.checked_mul(10)?.checked_add(i32::from(byte - b'0'))?,
            b'_' if index > 0
                && index + 1 < bytes.len()
                && bytes[index - 1].is_ascii_digit()
                && bytes[index + 1].is_ascii_digit() => {}
            _ => return None,
        }
    }
    if negative {
        value.checked_neg()
    } else {
        Some(value)
    }
}

fn decimal_digits(value: u128) -> u32 {
    if value == 0 {
        0
    } else {
        value.ilog10() + 1
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_add(
    out: *mut TyrusDecimal,
    left: *const TyrusDecimal,
    right: *const TyrusDecimal,
) {
    let (Some(left), Some(right), Some(out)) = (
        unsafe { left.as_ref() },
        unsafe { right.as_ref() },
        unsafe { out.as_mut() },
    ) else {
        decimal_value_overflow();
    };
    *out = left.add(*right);
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_sub(
    out: *mut TyrusDecimal,
    left: *const TyrusDecimal,
    right: *const TyrusDecimal,
) {
    let (Some(left), Some(right), Some(out)) = (
        unsafe { left.as_ref() },
        unsafe { right.as_ref() },
        unsafe { out.as_mut() },
    ) else {
        decimal_value_overflow();
    };
    *out = left.sub(*right);
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_mul(
    out: *mut TyrusDecimal,
    left: *const TyrusDecimal,
    right: *const TyrusDecimal,
) {
    let (Some(left), Some(right), Some(out)) = (
        unsafe { left.as_ref() },
        unsafe { right.as_ref() },
        unsafe { out.as_mut() },
    ) else {
        decimal_value_overflow();
    };
    *out = left.mul(*right);
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_div(
    out: *mut TyrusDecimal,
    left: *const TyrusDecimal,
    right: *const TyrusDecimal,
) {
    let (Some(left), Some(right), Some(out)) = (
        unsafe { left.as_ref() },
        unsafe { right.as_ref() },
        unsafe { out.as_mut() },
    ) else {
        decimal_value_overflow();
    };
    *out = left.div(*right);
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_pow(
    out: *mut TyrusDecimal,
    left: *const TyrusDecimal,
    right: *const TyrusDecimal,
) {
    let (Some(left), Some(right), Some(out)) = (
        unsafe { left.as_ref() },
        unsafe { right.as_ref() },
        unsafe { out.as_mut() },
    ) else {
        decimal_value_overflow();
    };
    *out = left.pow(*right);
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_to_i128(value: *const TyrusDecimal) -> i128 {
    let Some(value) = (unsafe { value.as_ref() }) else {
        decimal_value_overflow();
    };
    value.to_i128_exact()
}

/// Parses a whole decimal string into a boxed optional `decimal` payload. It
/// deliberately accepts no `d`/`D` suffix because the suffix belongs to source
/// code, not user data.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_decimal(text: *const c_char) -> *mut TyrusDecimal {
    if text.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(text) = unsafe { CStr::from_ptr(text) }.to_str() else {
        return std::ptr::null_mut();
    };
    TyrusDecimal::parse(text)
        .map(|value| Box::into_raw(Box::new(value)))
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_decimal_compare(
    left: *const TyrusDecimal,
    right: *const TyrusDecimal,
) -> i32 {
    let (Some(left), Some(right)) = (unsafe { left.as_ref() }, unsafe { right.as_ref() }) else {
        decimal_value_overflow();
    };
    match left.compare(*right) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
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

    fn rendered_decimal(coefficient: i128, exponent: i32) -> String {
        let mut fds = [0; 2];
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        tyrus_decimal_print(coefficient, exponent, fds[1]);
        assert_eq!(unsafe { libc::close(fds[1]) }, 0);
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 64];
        loop {
            let read = unsafe { libc::read(fds[0], buffer.as_mut_ptr().cast(), buffer.len()) };
            if read <= 0 {
                break;
            }
            bytes.extend_from_slice(&buffer[..read as usize]);
        }
        assert_eq!(unsafe { libc::close(fds[0]) }, 0);
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn decimal_helpers_avoid_binary_addition_artifacts() {
        assert_eq!(tyrus_math_precise_add(0.1, 0.2), 0.3);
        assert_eq!(tyrus_math_precise_sub(0.3, 0.1), 0.2);
        assert_eq!(tyrus_math_precise_mul(0.1, 0.2), 0.02);
        assert_eq!(tyrus_math_precise_div(0.3, 0.1), 3.0);
        assert_eq!(tyrus_math_precise_pow(5.0, 3.0), 125.0);
    }

    #[test]
    fn decimal_print_is_canonical_and_does_not_need_a_string_value() {
        assert_eq!(rendered_decimal(100, -2), "1");
        assert_eq!(rendered_decimal(1, -3), "0.001");
        assert_eq!(rendered_decimal(-1230, -2), "-12.3");
        assert_eq!(rendered_decimal(12, 3), "12000");
    }

    #[test]
    fn decimal_add_and_sub_preserve_the_base_ten_value() {
        let left = TyrusDecimal {
            coefficient: 1,
            exponent: -1,
        };
        let right = TyrusDecimal {
            coefficient: 2,
            exponent: -1,
        };
        assert_eq!(
            left.add(right),
            TyrusDecimal {
                coefficient: 3,
                exponent: -1
            }
        );
        assert_eq!(
            left.sub(right),
            TyrusDecimal {
                coefficient: -1,
                exponent: -1
            }
        );
        assert_eq!(
            TyrusDecimal {
                coefficient: 100,
                exponent: -2,
            }
            .add(TyrusDecimal {
                coefficient: 2,
                exponent: -1,
            }),
            TyrusDecimal {
                coefficient: 12,
                exponent: -1,
            }
        );
    }

    #[test]
    fn decimal_multiplication_preserves_the_base_ten_value() {
        assert_eq!(
            TyrusDecimal {
                coefficient: 1,
                exponent: -1,
            }
            .mul(TyrusDecimal {
                coefficient: 2,
                exponent: -1,
            }),
            TyrusDecimal {
                coefficient: 2,
                exponent: -2,
            }
        );
    }

    #[test]
    fn decimal_multiplication_rounds_products_larger_than_i128_to_34_digits() {
        let maximum = TyrusDecimal {
            coefficient: 9_999_999_999_999_999_999_999_999_999_999_999,
            exponent: 0,
        };
        assert_eq!(
            maximum.mul(maximum),
            TyrusDecimal {
                coefficient: 9_999_999_999_999_999_999_999_999_999_999_998,
                exponent: 34,
            }
        );
    }

    #[test]
    fn decimal_division_uses_34_digits_and_half_even_rounding() {
        assert_eq!(
            TyrusDecimal {
                coefficient: 1,
                exponent: 0,
            }
            .div(TyrusDecimal {
                coefficient: 2,
                exponent: 0,
            }),
            TyrusDecimal {
                coefficient: 5,
                exponent: -1,
            }
        );
        assert_eq!(
            TyrusDecimal {
                coefficient: 1,
                exponent: 0,
            }
            .div(TyrusDecimal {
                coefficient: 3,
                exponent: 0,
            }),
            TyrusDecimal {
                coefficient: 3_333_333_333_333_333_333_333_333_333_333_333,
                exponent: -34,
            }
        );
        assert_eq!(
            TyrusDecimal {
                coefficient: 1,
                exponent: 0,
            }
            .div(TyrusDecimal {
                coefficient: 6,
                exponent: 0,
            }),
            TyrusDecimal {
                coefficient: 1_666_666_666_666_666_666_666_666_666_666_667,
                exponent: -34,
            }
        );
    }

    #[test]
    fn decimal_power_uses_integer_exponents_without_float_operations() {
        assert_eq!(
            TyrusDecimal {
                coefficient: 25,
                exponent: -1,
            }
            .pow(TyrusDecimal {
                coefficient: 2,
                exponent: 0,
            }),
            TyrusDecimal {
                coefficient: 625,
                exponent: -2,
            }
        );
        assert_eq!(
            TyrusDecimal {
                coefficient: 5,
                exponent: 0,
            }
            .pow(TyrusDecimal {
                coefficient: 0,
                exponent: 0,
            }),
            TyrusDecimal {
                coefficient: 1,
                exponent: 0,
            }
        );
    }

    #[test]
    fn decimal_parser_accepts_the_decimal_grammar_without_a_suffix() {
        assert_eq!(
            TyrusDecimal::parse("19.3"),
            Some(TyrusDecimal {
                coefficient: 193,
                exponent: -1,
            })
        );
        assert_eq!(
            TyrusDecimal::parse("-1_250.00e-2"),
            Some(TyrusDecimal {
                coefficient: -125,
                exponent: -1,
            })
        );
        assert_eq!(
            TyrusDecimal::parse("0.000"),
            Some(TyrusDecimal {
                coefficient: 0,
                exponent: 0
            })
        );
        assert_eq!(TyrusDecimal::parse("19.3d"), None);
        assert_eq!(TyrusDecimal::parse("1e6145"), None);
        assert_eq!(TyrusDecimal::parse("1__2"), None);
        assert_eq!(TyrusDecimal::parse(".1"), None);
        assert_eq!(TyrusDecimal::parse("1."), None);
    }

    #[test]
    fn decimal_to_integer_requires_an_exact_integral_value() {
        assert_eq!(
            TyrusDecimal {
                coefficient: 1200,
                exponent: -2,
            }
            .to_i128_exact(),
            12
        );
        assert_eq!(
            TyrusDecimal {
                coefficient: -12,
                exponent: 2,
            }
            .to_i128_exact(),
            -1200
        );
    }

    #[test]
    fn decimal_comparison_is_numeric_not_representation_based() {
        assert_eq!(
            TyrusDecimal {
                coefficient: 10,
                exponent: -1,
            }
            .compare(TyrusDecimal {
                coefficient: 1,
                exponent: 0,
            }),
            std::cmp::Ordering::Equal
        );
        assert_eq!(
            TyrusDecimal {
                coefficient: -1,
                exponent: 0,
            }
            .compare(TyrusDecimal {
                coefficient: -9,
                exponent: -1,
            }),
            std::cmp::Ordering::Less
        );
    }
}
