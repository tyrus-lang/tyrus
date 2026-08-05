---
title: Seleção e baixo nível
description: Funções de seleção e baixo nível exportadas por tyrus:math.
---

# Seleção e baixo nível

| Função | Assinatura | Descrição |
|--------|-----------|-----------|
| `max` | `(a: f64, b: f64) => f64` | Máximo |
| `min` | `(a: f64, b: f64) => f64` | Mínimo |
| `clamp` | `(value: f64, min: f64, max: f64) => f64` | Limita valor ao intervalo |
| `clampMin` | `(value: f64, min: f64) => f64` | Garante valor mínimo |
| `clampMax` | `(value: f64, max: f64) => f64` | Garante valor máximo |
| `imul` | `(a: i32, b: i32) => i32` | Multiplicação C-style 32-bit |
| `clz32` | `(x: i32) => i32` | Conta bits zero à esquerda em inteiro 32-bit |
