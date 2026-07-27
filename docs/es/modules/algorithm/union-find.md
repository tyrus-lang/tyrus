---
title: UnionFind
description: "Estructura de datos disjoint set (union-find) de tyrus:algorithm."
---

# UnionFind

`UnionFind<T>` implementa una estructura de datos disjoint set (union-find) con compresión de camino y unión por rango. Mantiene una colección de conjuntos no superpuestos y soporta operaciones eficientes de unión y búsqueda.

## Construcción

| Sintaxis | Descripción |
|----------|-------------|
| `UnionFind<u32>(n)` | Crea un nuevo conjunto disjunto con `n` elementos indexados de `0` a `n - 1` |
| `UnionFind<u8>(n)` | Igual, con tipo de elemento `u8` |
| `UnionFind<u16>(n)` | Igual, con tipo de elemento `u16` |
| `UnionFind<u64>(n)` | Igual, con tipo de elemento `u64` |

Solo se permiten tipos de enteros sin signo como tipo de elemento.

## Métodos

| Método | Firma | Retorna | Descripción |
|--------|-------|---------|-------------|
| `find` | `(T) => T` | `T` | Representante raíz del conjunto que contiene `x` |
| `union` | `(T, T) => boolean` | `boolean` | Fusiona conjuntos; retorna `true` si hubo fusión |
| `connected` | `(T, T) => boolean` | `boolean` | Si `x` e `y` pertenecen al mismo conjunto |
| `setCount` | `() => T` | `T` | Número de conjuntos disjuntos |
| `dispose` | `() => void` | `void` | Libera el handle nativo |

Los elementos son enteros indexados desde `0` hasta `n - 1`. El handle nativo no se libera automáticamente; llame a `dispose()` determinísticamente o asegúrese de que la variable salga del ámbito.

## Complejidad

| Operación | Complejidad Temporal |
|-----------|----------------------|
| `find` | Amortizado O(α(n)) — prácticamente constante |
| `union` | Amortizado O(α(n)) — prácticamente constante |
| `connected` | Amortizado O(α(n)) — prácticamente constante |
| `setCount` | O(1) |

Donde α es la función inversa de Ackermann, que es efectivamente constante para todas las entradas prácticas.

## Ejemplos

### Construcción

```tyrus
import { UnionFind } from "tyrus:algorithm";

const uf = UnionFind<u32>(10);
```

### find

```tyrus
const uf = UnionFind<u32>(5);

console.log(uf.find(0));  // 0
console.log(uf.find(3));  // 3

uf.union(0, 1);
uf.union(1, 2);

console.log(uf.find(2));  // 0

uf.dispose();
```

### union

```tyrus
const uf = UnionFind<u32>(5);

console.log(uf.union(0, 1));  // true
console.log(uf.union(2, 3));  // true
console.log(uf.union(0, 1));  // false

uf.dispose();
```

### connected

```tyrus
const uf = UnionFind<u32>(5);

uf.union(0, 1);
uf.union(2, 3);

console.log(uf.connected(0, 1));  // true
console.log(uf.connected(0, 3));  // false
console.log(uf.connected(2, 3));  // true

uf.dispose();
```

### setCount

```tyrus
const uf = UnionFind<u32>(5);

console.log(uf.setCount());  // 5

uf.union(0, 1);
uf.union(2, 3);

console.log(uf.setCount());  // 3

uf.dispose();
```

### dispose

```tyrus
const uf = UnionFind<u32>(5);
uf.dispose();
```
