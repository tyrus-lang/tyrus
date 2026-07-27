---
title: BinaryHeap
description: "Cola de prioridad max-heap binaria de tyrus:algorithm."
---

# BinaryHeap

`BinaryHeap<T>` implementa una cola de prioridad **max-heap** binaria implementada nativamente en Rust. Los elementos se ordenan por valor usando un comparador nativo generado por tipo de elemento; el elemento más grande siempre está en la cima.

## Construcción

| Sintaxis | Descripción |
|----------|-------------|
| `BinaryHeap<T>()` | Crea una nueva cola vacía con capacidad predeterminada |

El parámetro de tipo `T` determina el tipo de elemento. `T` puede ser cualquier tipo de entero, punto flutuante o cadena comparable (`i8`–`i128`, `u8`–`u128`, `f32`, `f64`, `string`).

## Métodos

| Método | Firma | Retorna | Descripción |
|--------|-------|---------|-------------|
| `push` | `(T) => void` | `void` | Inserta un elemento |
| `pop` | `() => T?` | `T?` | Elimina y retorna el elemento más grande, o vacío si está vacío |
| `peek` | `() => T?` | `T?` | Retorna el elemento más grande sin eliminarlo, o vacío si está vacío |
| `len` | `() => usize` | `usize` | Número de elementos |
| `isEmpty` | `() => boolean` | `boolean` | Si la cola no tiene elementos |
| `clear` | `() => void` | `void` | Elimina todos los elementos |
| `dispose` | `() => void` | `void` | Libera el handle nativo |

El handle nativo no se libera automáticamente; llame a `dispose()` determinísticamente o asegúrese de que la variable salga del ámbito.

## Complejidad

| Operación | Complejidad Temporal |
|-----------|----------------------|
| `push` | O(log n) |
| `pop` | O(log n) |
| `peek` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) |

## Ejemplos

### Construcción

```tyrus
import { BinaryHeap } from "tyrus:algorithm";

const bh = BinaryHeap<i32>();
```

### push

```tyrus
const bh = BinaryHeap<i32>();

bh.push(10);
bh.push(3);
bh.push(7);

console.log(bh.len());  // 3

bh.dispose();
```

### pop

```tyrus
const bh = BinaryHeap<i32>();

bh.push(10);
bh.push(3);
bh.push(7);

console.log(bh.pop());  // 10
console.log(bh.pop());  // 7
console.log(bh.pop());  // 3
console.log(bh.pop());  // empty

bh.dispose();
```

### peek

```tyrus
const bh = BinaryHeap<i32>();

bh.push(10);
bh.push(3);

console.log(bh.peek());  // 10

bh.dispose();
```

### len

```tyrus
const bh = BinaryHeap<i32>();

console.log(bh.len());  // 0

bh.push(5);
bh.push(1);

console.log(bh.len());  // 2

bh.dispose();
```

### isEmpty

```tyrus
const bh = BinaryHeap<i32>();

console.log(bh.isEmpty());  // true

bh.push(1);

console.log(bh.isEmpty());  // false

bh.dispose();
```

### clear

```tyrus
const bh = BinaryHeap<i32>();

bh.push(10);
bh.push(3);
bh.push(7);

console.log(bh.len());  // 3

bh.clear();

console.log(bh.isEmpty());  // true
console.log(bh.len());      // 0

bh.dispose();
```

### dispose

```tyrus
const bh = BinaryHeap<i32>();
bh.dispose();
```
