---
title: Advanced utilities
description: Advanced utility math functions exported by tyrus:math.
---

# Advanced utilities

| Function | Signature | Description |
|----------|-----------|-------------|
| `approxEqual` | `(a: f64, b: f64, tolerance?: f64) => boolean` | Compare floats within tolerance |
| `lerp` | `(start: f64, end: f64, amount: f64) => f64` | Linear interpolation |
| `inverseLerp` | `(start: f64, end: f64, value: f64) => f64` | Inverse linear interpolation |
| `remap` | `(value: f64, inMin: f64, inMax: f64, outMin: f64, outMax: f64) => f64` | Remap value between ranges |
| `smoothstep` | `(edge0: f64, edge1: f64, x: f64) => f64` | Smooth Hermite interpolation |
| `gcd` | `(a: u32, b: u32) => u32` | Greatest common divisor |
| `lcm` | `(a: u32, b: u32) => u32` | Least common multiple |
| `randomRange` | `(min: f64, max: f64) => f64` | Random float in half-open interval |
| `precise` | `(a: f64, b: f64) => f64` | Exact decimal addition (avoids binary floating-point artifacts) |
