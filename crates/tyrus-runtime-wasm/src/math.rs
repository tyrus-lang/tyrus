//! Math operations for WASM runtime. Pure functions, no side effects.

/// Absolute value.
#[no_mangle]
pub extern "C" fn tyrus_math_abs(x: f64) -> f64 {
    x.abs()
}

/// Sign: -1.0, 0.0, or 1.0.
#[no_mangle]
pub extern "C" fn tyrus_math_sign(x: f64) -> f64 {
    x.signum()
}

#[no_mangle]
pub extern "C" fn tyrus_math_sqrt(x: f64) -> f64 {
    x.sqrt()
}

#[no_mangle]
pub extern "C" fn tyrus_math_cbrt(x: f64) -> f64 {
    x.cbrt()
}

#[no_mangle]
pub extern "C" fn tyrus_math_floor(x: f64) -> f64 {
    x.floor()
}

#[no_mangle]
pub extern "C" fn tyrus_math_ceil(x: f64) -> f64 {
    x.ceil()
}

#[no_mangle]
pub extern "C" fn tyrus_math_trunc(x: f64) -> f64 {
    x.trunc()
}

#[no_mangle]
pub extern "C" fn tyrus_math_round(x: f64) -> f64 {
    x.round()
}

#[no_mangle]
pub extern "C" fn tyrus_math_sin(x: f64) -> f64 {
    x.sin()
}

#[no_mangle]
pub extern "C" fn tyrus_math_cos(x: f64) -> f64 {
    x.cos()
}

#[no_mangle]
pub extern "C" fn tyrus_math_tan(x: f64) -> f64 {
    x.tan()
}

#[no_mangle]
pub extern "C" fn tyrus_math_asin(x: f64) -> f64 {
    x.asin()
}

#[no_mangle]
pub extern "C" fn tyrus_math_acos(x: f64) -> f64 {
    x.acos()
}

#[no_mangle]
pub extern "C" fn tyrus_math_atan(x: f64) -> f64 {
    x.atan()
}

#[no_mangle]
pub extern "C" fn tyrus_math_atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}

#[no_mangle]
pub extern "C" fn tyrus_math_sinh(x: f64) -> f64 {
    x.sinh()
}

#[no_mangle]
pub extern "C" fn tyrus_math_cosh(x: f64) -> f64 {
    x.cosh()
}

#[no_mangle]
pub extern "C" fn tyrus_math_tanh(x: f64) -> f64 {
    x.tanh()
}

#[no_mangle]
pub extern "C" fn tyrus_math_exp(x: f64) -> f64 {
    x.exp()
}

#[no_mangle]
pub extern "C" fn tyrus_math_log(x: f64) -> f64 {
    x.ln()
}

#[no_mangle]
pub extern "C" fn tyrus_math_log10(x: f64) -> f64 {
    x.log10()
}

#[no_mangle]
pub extern "C" fn tyrus_math_log2(x: f64) -> f64 {
    x.log2()
}

#[no_mangle]
pub extern "C" fn tyrus_math_pow(base: f64, exp: f64) -> f64 {
    base.powf(exp)
}

#[no_mangle]
pub extern "C" fn tyrus_math_max(a: f64, b: f64) -> f64 {
    a.max(b)
}

#[no_mangle]
pub extern "C" fn tyrus_math_min(a: f64, b: f64) -> f64 {
    a.min(b)
}

#[no_mangle]
pub extern "C" fn tyrus_math_imul(a: i32, b: i32) -> i32 {
    a.wrapping_mul(b)
}

#[no_mangle]
pub extern "C" fn tyrus_math_clz32(x: i32) -> i32 {
    x.leading_zeros() as i32
}

/// Approximate equality with optional tolerance (pointer, null = default epsilon).
///
/// # Safety
/// `tolerance` must be null or a valid `*const f64`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_math_approx_equal(a: f64, b: f64, tolerance: *const f64) -> bool {
    let eps = if tolerance.is_null() {
        f64::EPSILON
    } else {
        *tolerance
    };
    (a - b).abs() <= eps
}

#[no_mangle]
pub extern "C" fn tyrus_math_clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

#[no_mangle]
pub extern "C" fn tyrus_math_clamp_min(value: f64, min: f64) -> f64 {
    value.max(min)
}

#[no_mangle]
pub extern "C" fn tyrus_math_clamp_max(value: f64, max: f64) -> f64 {
    value.min(max)
}

#[no_mangle]
pub extern "C" fn tyrus_math_lerp(start: f64, end: f64, amount: f64) -> f64 {
    start + (end - start) * amount
}

#[no_mangle]
pub extern "C" fn tyrus_math_inverse_lerp(start: f64, end: f64, value: f64) -> f64 {
    if (end - start).abs() < f64::EPSILON {
        return 0.0;
    }
    (value - start) / (end - start)
}

/// Remap `value` from `[in_min, in_max]` to `[out_min, out_max]`.
#[no_mangle]
pub extern "C" fn tyrus_math_remap(
    value: f64,
    in_min: f64,
    in_max: f64,
    out_min: f64,
    out_max: f64,
) -> f64 {
    let t = tyrus_math_inverse_lerp(in_min, in_max, value);
    tyrus_math_lerp(out_min, out_max, t)
}

#[no_mangle]
pub extern "C" fn tyrus_math_deg_to_rad(degrees: f64) -> f64 {
    degrees * std::f64::consts::PI / 180.0
}

#[no_mangle]
pub extern "C" fn tyrus_math_rad_to_deg(radians: f64) -> f64 {
    radians * 180.0 / std::f64::consts::PI
}

/// Greatest common divisor (unsigned).
#[no_mangle]
pub extern "C" fn tyrus_math_gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let temp = b;
        b = a % b;
        a = temp;
    }
    a
}

/// Least common multiple (unsigned).
#[no_mangle]
pub extern "C" fn tyrus_math_lcm(a: u32, b: u32) -> u32 {
    if a == 0 || b == 0 {
        return 0;
    }
    a / tyrus_math_gcd(a, b) * b
}

/// Random float in [min, max).
///
/// This module runs on `wasm32-unknown-unknown` with no host imports (by
/// design, to preserve the playground's execution sandbox — see
/// `playground/frontend/js/worker-runtime.js`), so there is no clock, no
/// `getrandom`/WASI entropy source, and no OS randomness available. Reaching
/// for `std::time::SystemTime`/`UNIX_EPOCH` here traps the whole module: on
/// this target `std` has no clock backend and panics internally the first
/// time it is asked for the time.
///
/// Instead we use a small xorshift64 PRNG seeded from a source that is
/// always available without I/O: a monotonically increasing call counter
/// mixed with the stack address of a local variable (which varies across
/// calls because of the call stack depth/layout at the point of the call).
/// This is deterministic across separate executions of the same binary and
/// is NOT cryptographically secure — it must never be used for anything
/// security-sensitive (tokens, keys, nonces, etc.). It is adequate only for
/// playground-style demonstrations of "randomness".
#[no_mangle]
pub extern "C" fn tyrus_math_random_range(min: f64, max: f64) -> f64 {
    use std::sync::atomic::{AtomicU64, Ordering};

    static CALL_COUNTER: AtomicU64 = AtomicU64::new(0x9E3779B97F4A7C15);

    // A local variable's address changes with stack depth/layout between
    // calls, giving a cheap source of per-call variation without any I/O.
    let stack_marker: u8 = 0;
    let address_bits = &stack_marker as *const u8 as usize as u64;

    let counter = CALL_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut state =
        counter ^ address_bits ^ 0xD1B5_4A32_D192_ED03u64.wrapping_mul(counter.wrapping_add(1));
    if state == 0 {
        state = 0x9E3779B97F4A7C15;
    }

    // xorshift64
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;

    let uniform = (state as f64) / (u64::MAX as f64);
    min + uniform * (max - min)
}

/// Smoothstep interpolation.
#[no_mangle]
pub extern "C" fn tyrus_math_smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Hypotenuse: sqrt(x² + y²).
#[no_mangle]
pub extern "C" fn tyrus_math_hypot(x: f64, y: f64) -> f64 {
    x.hypot(y)
}

/// Power with integer exponent.
#[no_mangle]
pub extern "C" fn tyrus_math_powi(base: f64, exp: i32) -> f64 {
    base.powi(exp)
}

/// Modular remainder (f64).
#[no_mangle]
pub extern "C" fn tyrus_math_fmod(x: f64, y: f64) -> f64 {
    x % y
}

/// Copy sign: returns `x` with the sign of `y`.
#[no_mangle]
pub extern "C" fn tyrus_math_copysign(x: f64, y: f64) -> f64 {
    x.copysign(y)
}

/// Factorial (u64). Returns 0 on overflow.
#[no_mangle]
pub extern "C" fn tyrus_math_factorial(n: u64) -> u64 {
    let mut result: u64 = 1;
    for i in 2..=n {
        result = match result.checked_mul(i) {
            Some(v) => v,
            None => return 0,
        };
    }
    result
}

/// Fibonacci (recursive, i64). Returns -1 on overflow.
#[no_mangle]
pub extern "C" fn tyrus_math_fibonacci(n: i64) -> i64 {
    fn fib(n: i64) -> Option<i64> {
        if n <= 0 {
            return Some(0);
        }
        if n == 1 {
            return Some(1);
        }
        let a = fib(n - 1)?;
        let b = fib(n - 2)?;
        a.checked_add(b)
    }
    fib(n).unwrap_or(-1)
}

/// Primality test.
#[no_mangle]
pub extern "C" fn tyrus_math_is_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    if n < 4 {
        return true;
    }
    if n % 2 == 0 || n % 3 == 0 {
        return false;
    }
    let mut i = 5;
    while i * i <= n {
        if n % i == 0 || n % (i + 2) == 0 {
            return false;
        }
        i += 6;
    }
    true
}

/// Next prime >= n.
#[no_mangle]
pub extern "C" fn tyrus_math_next_prime(n: u64) -> u64 {
    if n <= 2 {
        return 2;
    }
    let mut candidate = if n % 2 == 0 { n + 1 } else { n };
    while !tyrus_math_is_prime(candidate) {
        candidate += 2;
    }
    candidate
}

/// GCD for u32 (alias, same as gcd).
#[no_mangle]
pub extern "C" fn tyrus_math_powii(base: i32, exp: i32) -> i32 {
    if exp < 0 {
        return 0;
    }
    base.pow(exp as u32)
}

/// Sum of an array of f64 values.
/// # Safety
/// `data` must point to `len` contiguous f64 values.
#[no_mangle]
pub unsafe extern "C" fn tyrus_math_sum(data: *const f64, len: usize) -> f64 {
    let slice = std::slice::from_raw_parts(data, len);
    slice.iter().copied().sum()
}

/// Mean of an array of f64 values.
/// # Safety
/// `data` must point to `len` contiguous f64 values.
#[no_mangle]
pub unsafe extern "C" fn tyrus_math_mean(data: *const f64, len: usize) -> f64 {
    if len == 0 {
        return 0.0;
    }
    tyrus_math_sum(data, len) / len as f64
}
