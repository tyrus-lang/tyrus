---
title: Bubble sort
description: "Bubble Sort directo y un resultado de estudio inmutable con métricas deterministas."
---

# Bubble sort

El módulo ofrece dos funciones importadas. `bubbleSort(values)` devuelve una copia ascendente para uso directo, mientras que `bubbleSortInfo(values)` devuelve snapshots inmutables de la entrada y la salida y contadores semánticos para estudiar el algoritmo. Ninguna función modifica el array de entrada.

## Ejecución directa

| Firma | Retorno | Complejidad |
|-------|---------|-------------|
| `bubbleSort(values: i32[])` | `i32[]` | O(n²) en el peor caso y en el caso medio, O(n) en el mejor caso |

```tyrus
import { bubbleSort } from "tyrus:algorithm";
const sorted: i32[] = bubbleSort([2, 4, 1, 3]);
console.log(sorted[0], sorted[3]); // 1 4
```

## Resultado de estudio

| Export | Tipo | Finalidad |
|--------|------|-----------|
| `bubbleSortInfo(values: i32[])` | Función | Devuelve un `BubbleSortInfo` sin modificar `values` |
| `SortInfo` | Interfaz de datos | Campos de solo lectura comunes a los resultados de estudio de ordenación |
| `BubbleSortInfo` | Interfaz de datos que extiende `SortInfo` | Añade el conteo de pasadas de Bubble Sort |
| `SortInfoMethods` | Interfaz de comportamiento | Añade `original()`, `sorted()`, `comparisons()` y `swaps()` |
| `BubbleSortInfoMethods` | Interfaz de comportamiento | Añade `passes()` |

Las interfaces de datos exponen los campos de solo lectura `originalValues`, `sortedValues`, `comparisonCount`, `swapCount` y, en `BubbleSortInfo`, `passCount`. Los arrays son snapshots de solo lectura asignados independientemente de la entrada. Importe la interfaz de resultado y cada interfaz de comportamiento `at` cuyos métodos llame el archivo.

<!-- @include: ../../../.fragments/modules/algorithm/bubble-sort/study-result.md -->

## Definiciones de las métricas

- `comparisonCount` incrementa una vez por cada par adyacente evaluado por el bucle interno.
- `swapCount` incrementa una vez cuando una comparación adyacente intercambia dos valores.
- `passCount` incrementa después de cada recorrido completado del prefijo aún no ordenado, incluido el recorrido final que no hace intercambios y termina anticipadamente.
- Las entradas vacías o con un elemento realizan cero comparaciones, intercambios y pasadas.

Bubble Sort es estable porque los valores iguales nunca se intercambian. La variante instrumentada tiene el mismo tiempo O(n²) en el peor caso y O(n) en el mejor caso que la función directa, además de O(n) de almacenamiento en el resultado para los snapshots original y ordenado. Las características estáticas como estabilidad y complejidad permanecen en esta documentación en vez de repetirse en cada resultado. La API actual acepta intencionalmente solo `i32[]`.

