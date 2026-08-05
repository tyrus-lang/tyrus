---
title: Selección y bajo nivel
description: Funciones de selección y bajo nivel exportadas por tyrus:math.
---

# Selección y bajo nivel

| Función | Firma | Descripción |
|---------|-------|-------------|
| `max` | `(a: f64, b: f64) => f64` | Máximo |
| `min` | `(a: f64, b: f64) => f64` | Mínimo |
| `clamp` | `(value: f64, min: f64, max: f64) => f64` | Limita valor al intervalo |
| `clampMin` | `(value: f64, min: f64) => f64` | Garantiza valor mínimo |
| `clampMax` | `(value: f64, max: f64) => f64` | Garantiza valor máximo |
| `imul` | `(a: i32, b: i32) => i32` | Multiplicación C-style 32-bit |
| `clz32` | `(x: i32) => i32` | Cuenta bits cero a la izquierda en entero 32-bit |
