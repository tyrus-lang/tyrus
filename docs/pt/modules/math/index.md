---
title: Math
description: Constantes e funções matemáticas de tyrus:math.
---

# Math

`tyrus:math` fornece constantes e funções matemáticas. Todas as constantes são valores `f64` disponíveis em tempo de compilação sem custo de runtime.

```tyrus
import { PI, E, TAU } from "tyrus:math";

const circunferencia: f64 = TAU * 3.0;
```

## Constantes

| Constante | Valor | Descrição |
|-----------|-------|-----------|
| `PI` | `3.141592653589793` | Razão entre circunferência e diâmetro |
| `E` | `2.718281828459045` | Base dos logaritmos naturais |
| `LN2` | `0.6931471805599453` | Logaritmo natural de 2 |
| `LN10` | `2.302585092994046` | Logaritmo natural de 10 |
| `LOG2E` | `1.4426950408889634` | Logaritmo de E na base 2 |
| `LOG10E` | `0.4342944819032518` | Logaritmo de E na base 10 |
| `SQRT2` | `1.4142135623730951` | Raiz quadrada de 2 |
| `EPSILON` | `2.220446049250313e-16` | Menor diferença entre 1 e o próximo `f64` representável |
| `TAU` | `6.283185307179586` | Duas vezes PI (círculo completo em radianos) |

::: tip Constantes sem custo
Estas constantes são emitidas como globais inicializados no binário gerado. Importá-las não adiciona overhead de runtime além de ler um valor global.
:::
