---
title: Estatística e combinatória
description: Funções estatísticas e combinatórias exportadas por tyrus:math.
---

# Estatística e combinatória

| Função | Assinatura | Descrição |
|--------|-----------|-----------|
| `mean` | `(values: f64[]) => f64` | Média aritmética; `0.0` para array vazia |
| `median` | `(values: f64[]) => f64` | Mediana; `0.0` para array vazia |
| `mode` | `(values: f64[]) => f64` | Valor mais frequente; `0.0` para array vazia |
| `variance` | `(values: f64[]) => f64` | Variância populacional; `0.0` para array vazia |
| `stdDev` | `(values: f64[]) => f64` | Desvio padrão populacional; `0.0` para array vazia |
| `percentile` | `(p: f64, values: f64[]) => f64` | Percentil `p` (0-100) com interpolação linear; `0.0` para array vazia |
| `factorial` | `(n: u128) => u128` | `n!` |
| `permutation` | `(n: u128, k: u128) => u128` | `n! / (n - k)!` |
| `combination` | `(n: u128, k: u128) => u128` | `n! / (k! * (n - k)!)` |
