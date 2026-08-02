---
title: DoubleLinkedList
description: "Estrutura de dados de lista duplamente encadeada do tyrus:algorithm."
---

# DoubleLinkedList

`DoubleLinkedList<T>` implementa uma lista duplamente encadeada com inserção e remoção O(1) em ambas as extremidades.

## Construção

| Sintaxe | Descrição |
|--------|-------------|
| `DoubleLinkedList<T>()` | Cria uma nova lista duplamente encadeada vazia |
| `DoubleLinkedList.fromArray(arr)` | Cria uma lista duplamente encadeada com os elementos de `arr` em ordem |

O parâmetro de tipo `T` determina o tipo do elemento. `T` pode ser um tipo de valor escalar (`boolean`, `char`, inteiro ou float); valores possuídos pelo heap, como `string`, não são suportados.

## Métodos

| Método | Assinatura | Retorno | Descrição |
|--------|-----------|---------|-------------|
| `pushFront` | `(T) => void` | `void` | Adiciona um elemento à frente |
| `pushBack` | `(T) => void` | `void` | Adiciona um elemento ao final |
| `popFront` | `() => T?` | `T?` | Remove e retorna o elemento da frente, ou vazio se vazia |
| `popBack` | `() => T?` | `T?` | Remove e retorna o elemento do final, ou vazio se vazia |
| `front` | `() => T?` | `T?` | Retorna o elemento da frente sem removê-lo, ou vazio se vazia |
| `back` | `() => T?` | `T?` | Retorna o elemento do final sem removê-lo, ou vazio se vazia |
| `len` | `() => usize` | `usize` | Número de elementos |
| `isEmpty` | `() => boolean` | `boolean` | Se a lista não tem elementos |
| `clear` | `() => void` | `void` | Remove todos os elementos |

`popFront`, `popBack`, `front` e `back` retornam `T?` — chame com uma checagem de presença ou valor padrão.

## Complexidade

| Operação | Complexidade de Tempo |
|-----------|-----------------|
| `pushFront` | O(1) |
| `pushBack` | O(1) |
| `popFront` | O(1) |
| `popBack` | O(1) |
| `front` | O(1) |
| `back` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) |

## Exemplos

### Construção

```tyrus
import { DoubleLinkedList } from "tyrus:algorithm";

const dll = DoubleLinkedList<i32>();
```

### pushFront e pushBack

```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushFront(1);
dll.pushBack(2);
dll.pushBack(3);

console.log(dll.len());  // 3

```

### front e back

```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(10);
dll.pushBack(20);

const f: i32? = dll.front();
if (f) {
    console.log(f);  // 10
}

const b: i32? = dll.back();
if (b) {
    console.log(b);  // 20
}

```

### popFront

```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(1);
dll.pushBack(2);
dll.pushBack(3);

const p1: i32? = dll.popFront();
if (p1) {
    console.log(p1);  // 1
}

const p2: i32? = dll.popFront();
if (p2) {
    console.log(p2);  // 2
}

console.log(dll.len());  // 1

```

### popBack

```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(1);
dll.pushBack(2);
dll.pushBack(3);

const p: i32? = dll.popBack();
if (p) {
    console.log(p);  // 3
}

console.log(dll.len());  // 2

```

### len

```tyrus
const dll = DoubleLinkedList<i32>();

console.log(dll.len());  // 0

dll.pushBack(1);
dll.pushFront(2);

console.log(dll.len());  // 2

```

### isEmpty

```tyrus
const dll = DoubleLinkedList<i32>();

console.log(dll.isEmpty());  // true

dll.pushBack(1);

console.log(dll.isEmpty());  // false

```

### clear

```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(1);
dll.pushBack(2);
dll.pushBack(3);

console.log(dll.len());  // 3

dll.clear();

console.log(dll.isEmpty());  // true
console.log(dll.len());      // 0

```

### fromArray

```tyrus
const vals: i32[] = [7, 8, 9];
const dll = DoubleLinkedList.fromArray(vals);

console.log(dll.len());  // 3

const f: i32? = dll.front();
if (f) {
    console.log(f);  // 7
}

const b: i32? = dll.back();
if (b) {
    console.log(b);  // 9
}
```
