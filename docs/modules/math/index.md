---
title: Math
description: Mathematical constants and functions from tyrus:math.
---

# Math

`tyrus:math` provides mathematical constants and functions. All constants are `f64` values available at compile time with zero runtime cost.

```tyrus
import { PI, E, TAU } from "tyrus:math";

const circumference: f64 = TAU * 3.0;
```

## Constants

| Constant | Value | Description |
|----------|-------|-------------|
| `PI` | `3.141592653589793` | Ratio of circumference to diameter |
| `E` | `2.718281828459045` | Base of natural logarithms |
| `LN2` | `0.6931471805599453` | Natural logarithm of 2 |
| `LN10` | `2.302585092994046` | Natural logarithm of 10 |
| `LOG2E` | `1.4426950408889634` | Base-2 logarithm of E |
| `LOG10E` | `0.4342944819032518` | Base-10 logarithm of E |
| `SQRT2` | `1.4142135623730951` | Square root of 2 |
| `EPSILON` | `2.220446049250313e-16` | Smallest difference between 1 and the next representable `f64` |
| `TAU` | `6.283185307179586` | Two times PI (full circle in radians) |

::: tip Zero-cost constants
These constants are emitted as initialized globals in the generated binary. Importing them does not add runtime overhead beyond reading a global value.
:::
