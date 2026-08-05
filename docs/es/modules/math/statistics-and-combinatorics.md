---
title: Estadística y combinatoria
description: Funciones estadísticas y combinatorias exportadas por tyrus:math.
---

# Estadística y combinatoria

| Función | Firma | Descripción |
|---------|-------|-------------|
| `mean` | `(values: f64[]) => f64` | Media aritmética; `0.0` para array vacía |
| `median` | `(values: f64[]) => f64` | Mediana; `0.0` para array vacía |
| `mode` | `(values: f64[]) => f64` | Valor más frecuente; `0.0` para array vacía |
| `variance` | `(values: f64[]) => f64` | Varianza poblacional; `0.0` para array vacía |
| `stdDev` | `(values: f64[]) => f64` | Desviación estándar poblacional; `0.0` para array vacía |
| `percentile` | `(p: f64, values: f64[]) => f64` | Percentil `p` (0-100) con interpolación lineal; `0.0` para array vacía |
| `factorial` | `(n: u128) => u128` | `n!` |
| `permutation` | `(n: u128, k: u128) => u128` | `n! / (n - k)!` |
| `combination` | `(n: u128, k: u128) => u128` | `n! / (k! * (n - k)!)` |
