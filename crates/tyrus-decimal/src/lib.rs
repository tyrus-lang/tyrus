//! Pure bounded decimal arithmetic shared by compile-time evaluation and the runtime.
//!
//! This crate intentionally contains no allocation, FFI, I/O, or process-abort
//! behavior. Consumers map [`DecimalError`] to their own diagnostic mechanism.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalError {
    OutOfRange,
    DivisionByZero,
    InvalidExponent,
    FractionalComponent,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    pub coefficient: i128,
    pub exponent: i32,
}

impl Decimal {
    pub const MAX_SIGNIFICANT_DIGITS: u32 = 34;
    pub const MIN_EXPONENT: i32 = -6_176;
    pub const MAX_ADJUSTED_EXPONENT: i32 = 6_144;

    pub const ZERO: Self = Self { coefficient: 0, exponent: 0 };
    pub const ONE: Self = Self { coefficient: 1, exponent: 0 };

    pub fn is_in_range(self) -> bool {
        if self.coefficient == 0 {
            return true;
        }
        let digits = self.coefficient.unsigned_abs().ilog10() + 1;
        self.exponent >= Self::MIN_EXPONENT && digits <= Self::MAX_SIGNIFICANT_DIGITS && self.exponent.checked_add(digits as i32 - 1).is_some_and(|exponent| exponent <= Self::MAX_ADJUSTED_EXPONENT)
    }

    pub fn normalized(mut self) -> Result<Self, DecimalError> {
        if self.coefficient == 0 {
            return Ok(Self::ZERO);
        }
        while self.coefficient % 10 == 0 {
            self.coefficient /= 10;
            self.exponent = self.exponent.checked_add(1).ok_or(DecimalError::OutOfRange)?;
        }
        self.is_in_range().then_some(self).ok_or(DecimalError::OutOfRange)
    }

    pub fn from_integer(value: i128) -> Self {
        Self { coefficient: value, exponent: 0 }
    }

    pub fn to_i128_exact(self) -> Result<i128, DecimalError> {
        let value = self.normalized()?;
        if value.exponent >= 0 {
            let power = u32::try_from(value.exponent).map_err(|_| DecimalError::OutOfRange)?;
            if power > 38 { return Err(DecimalError::OutOfRange); }
            return value.coefficient.checked_mul(10_i128.pow(power)).ok_or(DecimalError::OutOfRange);
        }
        let power = value.exponent.unsigned_abs();
        if power > 38 { return Err(DecimalError::FractionalComponent); }
        let divisor = 10_i128.pow(power);
        (value.coefficient % divisor == 0).then_some(value.coefficient / divisor).ok_or(DecimalError::FractionalComponent)
    }

    pub fn compare(self, other: Self) -> Result<std::cmp::Ordering, DecimalError> {
        let left = self.normalized()?;
        let right = other.normalized()?;
        if left.coefficient < 0 && right.coefficient >= 0 { return Ok(std::cmp::Ordering::Less); }
        if left.coefficient >= 0 && right.coefficient < 0 { return Ok(std::cmp::Ordering::Greater); }
        let left_digits = if left.coefficient == 0 { 1 } else { left.coefficient.unsigned_abs().ilog10() + 1 };
        let right_digits = if right.coefficient == 0 { 1 } else { right.coefficient.unsigned_abs().ilog10() + 1 };
        let left_magnitude = i64::from(left.exponent) + i64::from(left_digits);
        let right_magnitude = i64::from(right.exponent) + i64::from(right_digits);
        if left_magnitude != right_magnitude {
            let ordering = left_magnitude.cmp(&right_magnitude);
            return Ok(if left.coefficient < 0 { ordering.reverse() } else { ordering });
        }
        let exponent = left.exponent.min(right.exponent);
        let left_power = left.exponent.checked_sub(exponent).ok_or(DecimalError::OutOfRange)?;
        let right_power = right.exponent.checked_sub(exponent).ok_or(DecimalError::OutOfRange)?;
        Ok(scale_by_power_of_ten(left.coefficient, left_power as u32)?.cmp(&scale_by_power_of_ten(right.coefficient, right_power as u32)?))
    }

    pub fn add(self, other: Self) -> Result<Self, DecimalError> {
        let exponent = self.exponent.min(other.exponent);
        let left_power = self.exponent.checked_sub(exponent).ok_or(DecimalError::OutOfRange)?;
        let right_power = other.exponent.checked_sub(exponent).ok_or(DecimalError::OutOfRange)?;
        Self { coefficient: scale_by_power_of_ten(self.coefficient, left_power as u32)?.checked_add(scale_by_power_of_ten(other.coefficient, right_power as u32)?).ok_or(DecimalError::OutOfRange)?, exponent }.rounded_to_precision()
    }

    pub fn sub(self, other: Self) -> Result<Self, DecimalError> {
        self.add(Self { coefficient: other.coefficient.checked_neg().ok_or(DecimalError::OutOfRange)?, exponent: other.exponent })
    }

    pub fn rounded_to_precision(mut self) -> Result<Self, DecimalError> {
        if self.coefficient == 0 { return Ok(Self::ZERO); }
        let mut digits = self.coefficient.unsigned_abs().ilog10() + 1;
        while digits > Self::MAX_SIGNIFICANT_DIGITS {
            let remainder = self.coefficient % 10;
            self.coefficient /= 10;
            if remainder.unsigned_abs() > 5 || (remainder.unsigned_abs() == 5 && self.coefficient % 2 != 0) {
                self.coefficient = self.coefficient.checked_add(if remainder.is_negative() { -1 } else { 1 }).ok_or(DecimalError::OutOfRange)?;
            }
            self.exponent = self.exponent.checked_add(1).ok_or(DecimalError::OutOfRange)?;
            digits = self.coefficient.unsigned_abs().ilog10() + 1;
        }
        self.normalized()
    }
}

fn scale_by_power_of_ten(coefficient: i128, power: u32) -> Result<i128, DecimalError> {
    if power > 38 { return Err(DecimalError::OutOfRange); }
    coefficient.checked_mul(10_i128.pow(power)).ok_or(DecimalError::OutOfRange)
}
