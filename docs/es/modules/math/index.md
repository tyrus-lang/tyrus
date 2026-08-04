---
title: Math
description: Constantes y funciones matemáticas de tyrus:math.
---

# Math

`tyrus:math` proporciona constantes y funciones matemáticas. Todas las constantes son valores `f64` disponibles en tiempo de compilación sin costo de runtime.

```tyrus
import { PI, E, TAU } from "tyrus:math";

const circunferencia: f64 = TAU * 3.0;
```

## Constantes

| Constante | Valor | Descripción |
|-----------|-------|-------------|
| `PI` | `3.141592653589793` | Razón entre circunferencia y diámetro |
| `E` | `2.718281828459045` | Base de los logaritmos naturales |
| `LN2` | `0.6931471805599453` | Logaritmo natural de 2 |
| `LN10` | `2.302585092994046` | Logaritmo natural de 10 |
| `LOG2E` | `1.4426950408889634` | Logaritmo de E en base 2 |
| `LOG10E` | `0.4342944819032518` | Logaritmo de E en base 10 |
| `SQRT2` | `1.4142135623730951` | Raíz cuadrada de 2 |
| `EPSILON` | `2.220446049250313e-16` | Menor diferencia entre 1 y el siguiente `f64` representable |
| `TAU` | `6.283185307179586` | Dos veces PI (círculo completo en radianes) |

::: tip Constantes sin costo
Estas constantes se emiten como globales inicializadas en el binario generado. Importarlas no añade overhead de runtime más allá de leer un valor global.
:::
