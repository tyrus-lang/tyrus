---
title: Selection and low-level
description: Selection and low-level math functions exported by tyrus:math.
---

# Selection and low-level

| Function | Signature | Description |
|----------|-----------|-------------|
| `max` | `(a: f64, b: f64) => f64` | Maximum |
| `min` | `(a: f64, b: f64) => f64` | Minimum |
| `clamp` | `(value: f64, min: f64, max: f64) => f64` | Clamp value to range |
| `clampMin` | `(value: f64, min: f64) => f64` | Enforce minimum |
| `clampMax` | `(value: f64, max: f64) => f64` | Enforce maximum |
| `imul` | `(a: i32, b: i32) => i32` | C-style 32-bit multiplication |
| `clz32` | `(x: i32) => i32` | Count leading zeros in 32-bit integer |
