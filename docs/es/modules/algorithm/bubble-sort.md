---
title: Bubble sort
description: "Ejecución directa y observable de bubble sort en tyrus:algorithm."
---

# Bubble sort

El módulo ofrece dos APIs importadas. `bubbleSort(values)` devuelve inmediatamente una copia ascendente, mientras que `BubbleSort(values)` crea una ejecución observable para estudiar cada comparación e intercambio entre elementos adyacentes. Ninguna API modifica el array de entrada.

## Ejecución directa

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `bubbleSort(values: i32[])` | `i32[]` | O(n²) en el peor caso, O(n) en el mejor |

```tyrus
import { bubbleSort } from "tyrus:algorithm";
const sorted: i32[] = bubbleSort([2, 4, 1, 3]);
console.log(sorted[0], sorted[3]);  // 1 4
```

## Ejecución observable

| Firma | Retorno | Descripción |
|-----------|---------|-------------|
| `BubbleSort(values: i32[])` | `BubbleSort` | Crea una ejecución en el estado inicial del array |
| `step()` | `boolean` | Ejecuta exactamente una comparación adyacente e indica si ocurrió una comparación |
| `run()` | `i32[]` | Completa la ejecución y devuelve una copia del estado ordenado |
| `values()` | `i32[]` | Devuelve una copia del estado actual del array |
| `done()` | `boolean` | Indica si la ordenación terminó |
| `left()` | `usize` | Índice izquierdo de la comparación más reciente |
| `right()` | `usize` | Índice derecho de la comparación más reciente |
| `swapped()` | `boolean` | Indica si la comparación más reciente intercambió los valores |
| `pass()` | `usize` | Pasada, iniciada en cero, de la comparación más reciente |
| `comparisons()` | `usize` | Número de comparaciones desde la construcción o el reset |
| `swaps()` | `usize` | Número de intercambios desde la construcción o el reset |
| `reset()` | `void` | Restaura la entrada original y limpia el progreso y los contadores |

`BubbleSort` debe importarse explícitamente de `tyrus:algorithm`. La ejecución se libera automáticamente cuando su binding sale del ámbito.

<!-- @include: ../../../.fragments/modules/algorithm/bubble-sort/observable.md -->
