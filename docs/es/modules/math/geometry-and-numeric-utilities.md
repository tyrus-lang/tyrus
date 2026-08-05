---
title: Geometría y utilidades numéricas
description: Funciones de geometría y utilidades numéricas exportadas por tyrus:math.
---

# Geometría y utilidades numéricas

| Función | Firma | Descripción |
|---------|-------|-------------|
| `hypot` | `(x: f64, y: f64) => f64` | Norma Euclidiana `sqrt(x^2 + y^2)` |
| `toPolar` | `(x: f64, y: f64) => [f64, f64]` | Convierte Cartesianas a polares `(r, theta)` |
| `toCartesian` | `(r: f64, theta: f64) => [f64, f64]` | Convierte polares a Cartesianas `(x, y)` |
| `copysign` | `(x: f64, y: f64) => f64` | Copia signo de `y` a `x` |
| `fmod` | `(x: f64, y: f64) => f64` | Resto en punto flotante de `x / y` |
| `logBase` | `(x: f64, base: f64) => f64` | Logaritmo de `x` en la `base` dada |
| `powi` | `(x: f64, exp: i32) => f64` | `x` elevado a la potencia entera `exp` |
