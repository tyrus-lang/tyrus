---
title: Statistics and combinatorics
description: Statistical and combinatorial math functions exported by tyrus:math.
---

# Statistics and combinatorics

| Function | Signature | Description |
|----------|-----------|-------------|
| `mean` | `(values: f64[]) => f64` | Arithmetic mean; `0.0` for empty array |
| `median` | `(values: f64[]) => f64` | Median; `0.0` for empty array |
| `mode` | `(values: f64[]) => f64` | Most frequent value; `0.0` for empty array |
| `variance` | `(values: f64[]) => f64` | Population variance; `0.0` for empty array |
| `stdDev` | `(values: f64[]) => f64` | Population standard deviation; `0.0` for empty array |
| `percentile` | `(p: f64, values: f64[]) => f64` | `p`-th percentile (0-100) with linear interpolation; `0.0` for empty array |
| `factorial` | `(n: u128) => u128` | `n!` |
| `permutation` | `(n: u128, k: u128) => u128` | `n! / (n - k)!` |
| `combination` | `(n: u128, k: u128) => u128` | `n! / (k! * (n - k)!)` |
