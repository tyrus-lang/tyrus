---
title: Deque
description: "Estructura de datos cola de doble extremo de tyrus:algorithm."
---

# Deque

`Deque<T>` implementa una cola de doble extremo con inserción y eliminación O(1) amortizada en ambos extremos.

## Construcción

| Sintaxis | Descripción |
|----------|-------------|
| `Deque<T>()` | Crea un nuevo deque vacío |

El parámetro de tipo `T` determina el tipo del elemento. `T` puede ser un valor escalar (`boolean`, `char`, entero o float); los valores con propiedad en el heap, como `string`, no son compatibles.

## Métodos

| Método | Firma | Retorna | Descripción |
|--------|-------|---------|-------------|
| `pushFront` | `(T) => void` | `void` | Agrega un elemento al frente |
| `pushBack` | `(T) => void` | `void` | Agrega un elemento al final |
| `popFront` | `() => T?` | `T?` | Elimina y retorna el elemento del frente, o vacío si está vacío |
| `popBack` | `() => T?` | `T?` | Elimina y retorna el elemento del final, o vacío si está vacío |
| `peekFront` | `() => T?` | `T?` | Retorna el elemento del frente sin eliminar, o vacío si está vacío |
| `peekBack` | `() => T?` | `T?` | Retorna el elemento del final sin eliminar, o vacío si está vacío |
| `len` | `() => usize` | `usize` | Número de elementos |
| `isEmpty` | `() => boolean` | `boolean` | Si el deque no tiene elementos |
| `clear` | `() => void` | `void` | Elimina todos los elementos |
| `dispose` | `() => void` | `void` | Libera el handle nativo |

`popFront`, `popBack`, `peekFront` y `peekBack` retornan `T?` — llame con verificación de presencia o valor por defecto.

El handle nativo no se libera automáticamente; llame a `dispose()` determinísticamente o asegúrese de que la variable salga del ámbito.

## Complejidad

| Operación | Complejidad Temporal |
|-----------|----------------------|
| `pushFront` | O(1) |
| `pushBack` | Amortizado O(1) |
| `popFront` | O(1) |
| `popBack` | O(1) |
| `peekFront` | O(1) |
| `peekBack` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(1) |

## Ejemplos

### Construcción

```tyrus
import { Deque } from "tyrus:algorithm";

const dq = Deque<i32>();
```

### pushFront y pushBack

```tyrus
const dq = Deque<i32>();

dq.pushBack(2);
dq.pushBack(3);
dq.pushFront(1);

console.log(dq.len());  // 3

dq.dispose();
```

### popFront

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

console.log(dq.popFront());  // 1
console.log(dq.popFront());  // 2
console.log(dq.popFront());  // 3
console.log(dq.popFront());  // empty

dq.dispose();
```

### popBack

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

console.log(dq.popBack());  // 3
console.log(dq.popBack());  // 2
console.log(dq.popBack());  // 1
console.log(dq.popBack());  // empty

dq.dispose();
```

### peekFront y peekBack

```tyrus
const dq = Deque<i32>();

dq.pushBack(10);
dq.pushBack(20);

console.log(dq.peekFront());  // 10
console.log(dq.peekBack());   // 20

console.log(dq.len());  // 2

dq.dispose();
```

### len

```tyrus
const dq = Deque<i32>();

console.log(dq.len());  // 0

dq.pushBack(1);
dq.pushFront(2);

console.log(dq.len());  // 2

dq.dispose();
```

### isEmpty

```tyrus
const dq = Deque<i32>();

console.log(dq.isEmpty());  // true

dq.pushBack(1);

console.log(dq.isEmpty());  // false

dq.dispose();
```

### clear

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

console.log(dq.len());  // 3

dq.clear();

console.log(dq.isEmpty());  // true
console.log(dq.len());      // 0

dq.dispose();
```

### pushFront y popBack mixtos (comportamiento de cola)

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushFront(0);

console.log(dq.popBack());   // 2
console.log(dq.popFront());  // 0
console.log(dq.popBack());   // 1
console.log(dq.isEmpty());   // true

dq.dispose();
```

### dispose

```tyrus
const dq = Deque<i32>();
dq.dispose();
```
