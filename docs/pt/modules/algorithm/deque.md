---
title: Deque
description: "Estrutura de dados fila de duas pontas de tyrus:algorithm."
---

# Deque

`Deque<T>` implementa uma fila de duas pontas com inserção e remoção O(1) amortizado em ambas as extremidades.

## Construção

| Sintaxe | Descrição |
|---------|-----------|
| `Deque<T>()` | Cria um novo deque vazio |

O parâmetro de tipo `T` determina o tipo do elemento. `T` pode ser um valor escalar (`boolean`, `char`, inteiro ou float); valores com posse no heap, como `string`, não são aceitos.

## Métodos

| Método | Assinatura | Retorna | Descrição |
|--------|------------|---------|-----------|
| `pushFront` | `(T) => void` | `void` | Adiciona um elemento na frente |
| `pushBack` | `(T) => void` | `void` | Adiciona um elemento no final |
| `popFront` | `() => T?` | `T?` | Remove e retorna o elemento da frente, ou vazio se vazio |
| `popBack` | `() => T?` | `T?` | Remove e retorna o elemento do final, ou vazio se vazio |
| `peekFront` | `() => T?` | `T?` | Retorna o elemento da frente sem remover, ou vazio se vazio |
| `peekBack` | `() => T?` | `T?` | Retorna o elemento do final sem remover, ou vazio se vazio |
| `len` | `() => usize` | `usize` | Número de elementos |
| `isEmpty` | `() => boolean` | `boolean` | Se o deque não tem elementos |
| `clear` | `() => void` | `void` | Remove todos os elementos |
| `dispose` | `() => void` | `void` | Libera o handle nativo |

`popFront`, `popBack`, `peekFront` e `peekBack` retornam `T?` — chame com verificação de presença ou valor padrão.

O handle nativo não é liberado automaticamente; chame `dispose()` deterministicamente ou garanta que a variável saia de escopo.

## Complexidade

| Operação | Complexidade Temporal |
|----------|-----------------------|
| `pushFront` | O(1) |
| `pushBack` | Amortizado O(1) |
| `popFront` | O(1) |
| `popBack` | O(1) |
| `peekFront` | O(1) |
| `peekBack` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(1) |

## Exemplos

### Construção

```tyrus
import { Deque } from "tyrus:algorithm";

const dq = Deque<i32>();
```

### pushFront e pushBack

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

### peekFront e peekBack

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

### pushFront e popBack misturados (comportamento de fila)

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
