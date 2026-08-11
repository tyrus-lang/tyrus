---
title: Utilidades avanzadas
description: Funciones de utilidad avanzadas exportadas por tyrus:math.
---

# Utilidades avanzadas

| Función | Firma | Descripción |
|---------|-------|-------------|
| `approxEqual` | `(a: f64, b: f64, tolerance?: f64) => boolean` | Compara floats dentro de la tolerancia |
| `lerp` | `(start: f64, end: f64, amount: f64) => f64` | Interpolación lineal |
| `inverseLerp` | `(start: f64, end: f64, value: f64) => f64` | Interpolación lineal inversa |
| `remap` | `(value: f64, inMin: f64, inMax: f64, outMin: f64, outMax: f64) => f64` | Remapea valor entre escalas |
| `smoothstep` | `(edge0: f64, edge1: f64, x: f64) => f64` | Interpolación suave de Hermite |
| `gcd` | `(a: u32, b: u32) => u32` | Máximo divisor común |
| `lcm` | `(a: u32, b: u32) => u32` | Mínimo múltiplo común |
| `randomRange` | `(min: f64, max: f64) => f64` | Float aleatorio en el intervalo semiabierto |
| `precise` | `(expression: f64) => f64` | Aritmética decimal para una expresión (evita artefactos de punto flotante binario) |

#### `approxEqual()`

Verifica si dos floats son iguales dentro de una tolerancia opcional.

<SignatureBlock>approxEqual(a: f64, b: f64, tolerance?: f64): boolean</SignatureBlock>

<!-- @include: ../../../.fragments/modules/math/advanced-approxEqual.md -->

#### `lerp()`

Interpola linealmente entre dos valores.

<SignatureBlock>lerp(start: f64, end: f64, amount: f64): f64</SignatureBlock>

<!-- @include: ../../../.fragments/modules/math/advanced-lerp.md -->

#### `inverseLerp()`

Devuelve la fracción normalizada de donde un valor está entre dos extremos.

<SignatureBlock>inverseLerp(start: f64, end: f64, value: f64): f64</SignatureBlock>

<!-- @include: ../../../.fragments/modules/math/advanced-inverseLerp.md -->

#### `remap()`

Remapea un valor de un rango a otro.

<SignatureBlock>remap(value: f64, inMin: f64, inMax: f64, outMin: f64, outMax: f64): f64</SignatureBlock>

<!-- @include: ../../../.fragments/modules/math/advanced-remap.md -->

#### `smoothstep()`

Devuelve interpolación suave de Hermite entre dos bordes.

<SignatureBlock>smoothstep(edge0: f64, edge1: f64, x: f64): f64</SignatureBlock>

<!-- @include: ../../../.fragments/modules/math/advanced-smoothstep.md -->

#### `gcd()`

Devuelve el máximo divisor común de dos enteros sin signo.

<SignatureBlock>gcd(a: u32, b: u32): u32</SignatureBlock>

<!-- @include: ../../../.fragments/modules/math/advanced-gcd.md -->

#### `lcm()`

Devuelve el mínimo múltiplo común de dos enteros sin signo.

<SignatureBlock>lcm(a: u32, b: u32): u32</SignatureBlock>

<!-- @include: ../../../.fragments/modules/math/advanced-lcm.md -->

#### `randomRange()`

Devuelve un número floating-point aleatorio en el intervalo semiabierto `[min, max)`.

<SignatureBlock>randomRange(min: f64, max: f64): f64</SignatureBlock>

<!-- @include: ../../../.fragments/modules/math/advanced-randomRange.md -->

#### `precise()`

Realiza aritmética decimal para una expresión con `+`, `-`, `*`, `/` y `**`, evitando artefactos de punto flotante binario. Los exponentes deben ser enteros no negativos.

<SignatureBlock>precise(expression: f64): f64</SignatureBlock>

<!-- @include: ../../../.fragments/modules/math/advanced-precise.md -->
