---
title: LinkedList
description: "Estructura de datos de lista enlazada simple de tyrus:algorithm."
---

# LinkedList

`LinkedList<T>` implementa una lista enlazada simple con inserción y eliminación O(1) al frente.

## Construcción

| Sintaxis | Descripción |
|--------|-------------|
| `LinkedList<T>()` | Crea una nueva lista enlazada vacía |
| `LinkedList.fromArray(arr)` | Crea una lista enlazada con los elementos de `arr` en orden |

El parámetro de tipo `T` determina el tipo de elemento. `T` puede ser un tipo de valor escalar (`boolean`, `char`, entero o float); los valores propiedad del heap, como `string`, no son compatibles.

## Métodos

| Método | Firma | Retorno | Descripción |
|--------|-----------|---------|-------------|
| `pushFront` | `(T) => void` | `void` | Agrega un elemento al frente |
| `pushBack` | `(T) => void` | `void` | Agrega un elemento al final |
| `popFront` | `() => T?` | `T?` | Elimina y devuelve el elemento frontal, o vacío si está vacía |
| `popBack` | `() => T?` | `T?` | Elimina y devuelve el elemento final, o vacío si está vacía |
| `front` | `() => T?` | `T?` | Devuelve el elemento frontal sin eliminarlo, o vacío si está vacía |
| `back` | `() => T?` | `T?` | Devuelve el elemento final sin eliminarlo, o vacío si está vacía |
| `len` | `() => usize` | `usize` | Número de elementos |
| `isEmpty` | `() => boolean` | `boolean` | Si la lista no tiene elementos |
| `clear` | `() => void` | `void` | Elimina todos los elementos |

`popFront`, `popBack`, `front` y `back` devuelven `T?` — llame con una comprobación de presencia o un valor por defecto.

## Complejidad

| Operación | Complejidad de Tiempo |
|-----------|-----------------|
| `pushFront` | O(1) |
| `pushBack` | O(n) |
| `popFront` | O(1) |
| `popBack` | O(n) |
| `front` | O(1) |
| `back` | O(n) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) |

## Ejemplos

### Construcción

```tyrus
import { LinkedList } from "tyrus:algorithm";

const ll = LinkedList<i32>();
```

### pushFront y pushBack

```tyrus
const ll = LinkedList<i32>();

ll.pushFront(1);
ll.pushBack(2);
ll.pushBack(3);

console.log(ll.len());  // 3

```

### front y back

```tyrus
const ll = LinkedList<i32>();

ll.pushBack(10);
ll.pushBack(20);

const f: i32? = ll.front();
if (f) {
    console.log(f);  // 10
}

const b: i32? = ll.back();
if (b) {
    console.log(b);  // 20
}

```

### popFront

```tyrus
const ll = LinkedList<i32>();

ll.pushBack(1);
ll.pushBack(2);
ll.pushBack(3);

const p1: i32? = ll.popFront();
if (p1) {
    console.log(p1);  // 1
}

const p2: i32? = ll.popFront();
if (p2) {
    console.log(p2);  // 2
}

console.log(ll.len());  // 1

```

### popBack

```tyrus
const ll = LinkedList<i32>();

ll.pushBack(1);
ll.pushBack(2);
ll.pushBack(3);

const p: i32? = ll.popBack();
if (p) {
    console.log(p);  // 3
}

console.log(ll.len());  // 2

```

### len

```tyrus
const ll = LinkedList<i32>();

console.log(ll.len());  // 0

ll.pushBack(1);
ll.pushFront(2);

console.log(ll.len());  // 2

```

### isEmpty

```tyrus
const ll = LinkedList<i32>();

console.log(ll.isEmpty());  // true

ll.pushBack(1);

console.log(ll.isEmpty());  // false

```

### clear

```tyrus
const ll = LinkedList<i32>();

ll.pushBack(1);
ll.pushBack(2);
ll.pushBack(3);

console.log(ll.len());  // 3

ll.clear();

console.log(ll.isEmpty());  // true
console.log(ll.len());      // 0

```

### fromArray

```tyrus
const vals: i32[] = [7, 8, 9];
const ll = LinkedList.fromArray(vals);

console.log(ll.len());  // 3

const f: i32? = ll.front();
if (f) {
    console.log(f);  // 7
}

const b: i32? = ll.back();
if (b) {
    console.log(b);  // 9
}
```
