---
title: Geometry and numeric utilities
description: Geometry and numeric utility math functions exported by tyrus:math.
---

# Geometry and numeric utilities

| Function | Signature | Description |
|----------|-----------|-------------|
| `hypot` | `(x: f64, y: f64) => f64` | Euclidean norm `sqrt(x^2 + y^2)` |
| `toPolar` | `(x: f64, y: f64) => [f64, f64]` | Convert Cartesian to polar `(r, theta)` |
| `toCartesian` | `(r: f64, theta: f64) => [f64, f64]` | Convert polar to Cartesian `(x, y)` |
| `copysign` | `(x: f64, y: f64) => f64` | Copy sign of `y` to `x` |
| `fmod` | `(x: f64, y: f64) => f64` | Floating-point remainder of `x / y` |
| `logBase` | `(x: f64, base: f64) => f64` | Logarithm of `x` with given `base` |
| `powi` | `(x: f64, exp: i32) => f64` | `x` raised to integer power `exp` |
