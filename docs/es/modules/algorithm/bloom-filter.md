---
title: BloomFilter
description: "Estructura probabilística de pertenencia a conjuntos con tasa de falso positivo configurable de tyrus:algorithm."
---

# BloomFilter

`BloomFilter` implementa una estructura probabilística de pertenencia a conjuntos para claves `string`. Un `BloomFilter(k, m)` almacena claves en `m` bits usando `k` funciones de hash independientes: `contains` nunca reporta un falso negativo, pero puede reportar un falso positivo con una probabilidad que disminuye a medida que crece el número de bits por clave. No es genérico: ambos argumentos del constructor son `usize`.

## Construcción

| Sintaxis | Descripción |
|----------|-------------|
| `BloomFilter(k, m)` | Crea un nuevo filtro vacío con `k` funciones de hash sobre `m` bits |

## Métodos

| Método | Firma | Devuelve | Descripción |
|--------|-------|----------|-------------|
| `insert` | `(key: string) => void` | `void` | Agrega `key` al filtro |
| `contains` | `(key: string) => boolean` | `boolean` | Si `key` puede haber sido insertada; nunca es un falso negativo |

## Complejidad

| Operación | Complejidad Temporal |
|-----------|----------------------|
| `insert` | O(k) |
| `contains` | O(k) |
| `BloomFilter(k, m)` | O(m / 64 + k) |

## Ejemplos

### insert

```tyrus
import { BloomFilter } from "tyrus:algorithm";

const bf = BloomFilter(3, 256);
bf.insert("apple");
bf.insert("banana");
bf.insert("cherry");
bf.insert("date");

```

### contains

```tyrus
const bf = BloomFilter(3, 256);
bf.insert("apple");
bf.insert("banana");
bf.insert("cherry");
bf.insert("date");

console.log(bf.contains("apple"));   // true
console.log(bf.contains("banana"));  // true
console.log(bf.contains("egg"));     // false
console.log(bf.contains("fig"));     // false
console.log(bf.contains("grape"));   // false
console.log(bf.contains("honey"));   // false

```

El hashing es determinista, así que las ausencias anteriores están garantizadas, no son probabilísticas. `contains` sigue permitiendo falsos positivos en general: cuando el filtro está denso, una clave ausente puede compartir todas las `k` posiciones de bits con claves insertadas.
