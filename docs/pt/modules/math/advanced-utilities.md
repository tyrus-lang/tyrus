---
title: Utilitários avançados
description: Funções utilitárias avançadas exportadas por tyrus:math.
---

# Utilitários avançados

| Função | Assinatura | Descrição |
|--------|-----------|-----------|
| `approxEqual` | `(a: f64, b: f64, tolerance?: f64) => boolean` | Compara floats dentro da tolerância |
| `lerp` | `(start: f64, end: f64, amount: f64) => f64` | Interpolação linear |
| `inverseLerp` | `(start: f64, end: f64, value: f64) => f64` | Interpolação linear inversa |
| `remap` | `(value: f64, inMin: f64, inMax: f64, outMin: f64, outMax: f64) => f64` | Remapeia valor entre escalas |
| `smoothstep` | `(edge0: f64, edge1: f64, x: f64) => f64` | Interpolação suave de Hermite |
| `gcd` | `(a: u32, b: u32) => u32` | Máximo divisor comum |
| `lcm` | `(a: u32, b: u32) => u32` | Mínimo múltiplo comum |
| `randomRange` | `(min: f64, max: f64) => f64` | Float aleatório no intervalo semiaberto |
| `precise` | `(a: f64, b: f64) => f64` | Soma decimal exata (evita artefatos de ponto flutuante binário) |
