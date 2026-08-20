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

`popFront`, `popBack`, `peekFront` y `peekBack` retornan `T?` — llame con verificación de presencia o valor por defecto.

El handle nativo se libera automáticamente cuando la variable sale del ámbito.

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

```

### popFront

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

const p1: i32? = dq.popFront();
if (p1) {
    console.log(p1);  // 1
}

const p2: i32? = dq.popFront();
if (p2) {
    console.log(p2);  // 2
}

const p3: i32? = dq.popFront();
if (p3) {
    console.log(p3);  // 3
}

const p4: i32? = dq.popFront();
console.log(p4 ?? -1);  // -1

```

### popBack

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

const p1: i32? = dq.popBack();
if (p1) {
    console.log(p1);  // 3
}

const p2: i32? = dq.popBack();
if (p2) {
    console.log(p2);  // 2
}

const p3: i32? = dq.popBack();
if (p3) {
    console.log(p3);  // 1
}

const p4: i32? = dq.popBack();
console.log(p4 ?? -1);  // -1

```

### peekFront y peekBack

```tyrus
const dq = Deque<i32>();

dq.pushBack(10);
dq.pushBack(20);

const f: i32? = dq.peekFront();
if (f) {
    console.log(f);  // 10
}

const b: i32? = dq.peekBack();
if (b) {
    console.log(b);  // 20
}

console.log(dq.len());  // 2

```

### len

```tyrus
const dq = Deque<i32>();

console.log(dq.len());  // 0

dq.pushBack(1);
dq.pushFront(2);

console.log(dq.len());  // 2

```

### isEmpty

```tyrus
const dq = Deque<i32>();

console.log(dq.isEmpty());  // true

dq.pushBack(1);

console.log(dq.isEmpty());  // false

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

```

### pushFront y popBack mixtos (comportamiento de cola)

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushFront(0);

const p1: i32? = dq.popBack();
if (p1) {
    console.log(p1);  // 2
}

const p2: i32? = dq.popFront();
if (p2) {
    console.log(p2);  // 0
}

const p3: i32? = dq.popBack();
if (p3) {
    console.log(p3);  // 1
}

console.log(dq.isEmpty());  // true

```

