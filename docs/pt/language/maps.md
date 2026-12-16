---
title: Map
description: Coleções Map e seus métodos nativos.
---

# Map




## Métodos e propriedades nativos

| Membro | Assinatura | Comportamento |
| --- | --- | --- |
| `size` | `usize` | Quantidade de pares chave-valor. |
| `set` | `set(key: K, value: V): Map<K, V>` | Insere ou substitui o valor de uma chave e retorna o map. |
| `get` | `get(key: K): V?` | Retorna o valor ou ausência se a chave não existir. |
| `getOrInsert` | `getOrInsert(key: K, fallback: V): V` | Retorna o valor armazenado e insere o fallback apenas se a chave não existir. |
| `has` | `has(key: K): boolean` | Verifica se uma chave está presente. |
| `delete` | `delete(key: K): boolean` | Remove uma chave e informa se ela estava presente. |
| `keys` | `keys(): K[]` | Retorna as chaves como um array. |
| `values` | `values(): V[]` | Retorna os valores como um array. |
| `entries` | `entries(): [K, V][]` | Retorna os pares chave-valor como um array; também pode ser percorrido com `for...of`. |

## Map

<!-- @include: ../../.fragments/language/collections/map.md -->

`getOrInsert(key, value)` retorna o valor de `key`, inserindo `value` antes quando a chave está ausente. A expressão alternativa é lazy e só é executada quando a chave está ausente. O resultado é uma cópia do valor armazenado: alterá-lo não altera o map, então grave o novo valor com `set`.

Um map é dono dos seus valores. `set`, a atribuição por índice, `getOrInsert` e as entradas iniciais guardam uma cópia do valor recebido, e `get`, `map[key]`, `values()`, `entries()` e `for...of` devolvem cópias. Isso vale também para valores aninhados: `groups.get("all")?.push(item)` altera somente a cópia devolvida por `get`, então grave o novo array com `set`.

Um map pode ser criado a partir de qualquer array de pares, não só de um literal. Uma chave repetida mantém o último valor:

<!-- @include: ../../.fragments/language/collections/from-array.md -->
