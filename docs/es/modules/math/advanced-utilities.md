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
| `precise` | `(a: f64, b: f64) => f64` | Suma decimal exacta (evita artefactos de punto flotante binario) |
