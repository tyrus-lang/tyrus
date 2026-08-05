---
title: Geometria e utilitários numéricos
description: Funções de geometria e utilitários numéricos exportadas por tyrus:math.
---

# Geometria e utilitários numéricos

| Função | Assinatura | Descrição |
|--------|-----------|-----------|
| `hypot` | `(x: f64, y: f64) => f64` | Norma Euclidiana `sqrt(x^2 + y^2)` |
| `toPolar` | `(x: f64, y: f64) => [f64, f64]` | Converte Cartesianas para polares `(r, theta)` |
| `toCartesian` | `(r: f64, theta: f64) => [f64, f64]` | Converte polares para Cartesianas `(x, y)` |
| `copysign` | `(x: f64, y: f64) => f64` | Copia sinal de `y` para `x` |
| `fmod` | `(x: f64, y: f64) => f64` | Resto floating-point de `x / y` |
| `logBase` | `(x: f64, base: f64) => f64` | Logaritmo de `x` na `base` dada |
| `powi` | `(x: f64, exp: i32) => f64` | `x` elevado à potência inteira `exp` |
