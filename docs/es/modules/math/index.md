---
title: Math
description: Constantes y funciones matemáticas de tyrus:math.
---

# Math

`tyrus:math` proporciona constantes y funciones matemáticas. Todas las constantes son valores `f64` disponibles en tiempo de compilación sin costo de runtime.

## Imports

<SignatureBlock>import { PI, E, TAU } from "tyrus:math";</SignatureBlock>

## Elementos Exportados

| Elemento | Tipo | Finalidad |
|----------|------|-----------|
| [`Constants`](./constants.md) | constantes `f64` | Constantes matemáticas fundamentales |
| [`Functions`](./functions.md) | funciones nativas | Helpers básicos, trigonométricos, hiperbólicos, exponenciales, logaritmos y selección |

## Quick Start

Un ejemplo mínimo usando constantes matemáticas:

```tyrus
import { PI, TAU } from "tyrus:math";

const circumference: f64 = TAU * 3.0;
const area: f64 = PI * (2.0 * 2.0);
```

::: tip Constantes sin costo
Estas constantes se emiten como globales inicializadas en el binario generado. Importarlas no añade overhead de runtime más allá de leer un valor global.
:::
