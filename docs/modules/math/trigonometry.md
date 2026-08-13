---
title: Trigonometry
description: Trigonometric functions exported by tyrus:math.
---

# Trigonometry

| Function | Signature | Description |
|----------|-----------|-------------|
| `sin` | `(x: f64) => f64` | Sine |
| `cos` | `(x: f64) => f64` | Cosine |
| `tan` | `(x: f64) => f64` | Tangent |
| `asin` | `(x: f64) => f64` | Arc sine |
| `acos` | `(x: f64) => f64` | Arc cosine |
| `atan` | `(x: f64) => f64` | Arc tangent |
| `atan2` | `(y: f64, x: f64) => f64` | Arc tangent of `y/x` |
| `degToRad` | `(degrees: f64) => f64` | Convert degrees to radians |
| `radToDeg` | `(radians: f64) => f64` | Convert radians to degrees |

#### `sin()`

Returns the sine of an angle in radians.

<SignatureBlock>sin(x: f64): f64</SignatureBlock>

<!-- @include: ../../.fragments/modules/math/trigonometry-sin.md -->

#### `cos()`

Returns the cosine of an angle in radians.

<SignatureBlock>cos(x: f64): f64</SignatureBlock>

<!-- @include: ../../.fragments/modules/math/trigonometry-cos.md -->

#### `tan()`

Returns the tangent of an angle in radians.

<SignatureBlock>tan(x: f64): f64</SignatureBlock>

<!-- @include: ../../.fragments/modules/math/trigonometry-tan.md -->

#### `asin()`

Returns the arc sine (inverse sine) of a value in radians.

<SignatureBlock>asin(x: f64): f64</SignatureBlock>

<!-- @include: ../../.fragments/modules/math/trigonometry-asin.md -->

#### `acos()`

Returns the arc cosine (inverse cosine) of a value in radians.

<SignatureBlock>acos(x: f64): f64</SignatureBlock>

<!-- @include: ../../.fragments/modules/math/trigonometry-acos.md -->

#### `atan()`

Returns the arc tangent (inverse tangent) of a value in radians.

<SignatureBlock>atan(x: f64): f64</SignatureBlock>

<!-- @include: ../../.fragments/modules/math/trigonometry-atan.md -->

#### `atan2()`

Returns the arc tangent of `y/x`, handling the quadrant correctly.

<SignatureBlock>atan2(y: f64, x: f64): f64</SignatureBlock>

<!-- @include: ../../.fragments/modules/math/trigonometry-atan2.md -->

#### `degToRad()`

Converts an angle from degrees to radians.

<SignatureBlock>degToRad(degrees: f64): f64</SignatureBlock>

<!-- @include: ../../.fragments/modules/math/trigonometry-degToRad.md -->

#### `radToDeg()`

Converts an angle from radians to degrees.

<SignatureBlock>radToDeg(radians: f64): f64</SignatureBlock>

<!-- @include: ../../.fragments/modules/math/trigonometry-radToDeg.md -->
