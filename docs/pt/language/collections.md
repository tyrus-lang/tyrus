---
title: Coleções
description: Arrays, tuplas, Record, Set, Map, métodos funcionais, ordenação, flattening e comportamento nativo de coleções.
---

# Coleções

Coleções em tyrus mantêm sintaxe TypeScript-like enquanto usam layouts de memória nativos e tipos estáticos.

## Arrays

```tyrus
const names: string[] = ["Ada", "Linus"];
const first: string = names[0];
const count: usize = names.length;

let statuses: Array<i32> = [200, 201];
statuses[1] = 204;
statuses.push(202);

const successful: boolean = statuses.includes(200);
const page: i32[] = statuses.slice(0, 2);
const immutableReverse: i32[] = statuses.toReversed();
```

Tanto `T[]` quanto `Array<T>` são aceitos. Leituras e escritas indexadas fazem bounds checks em runtime. Métodos mutáveis exigem receiver `let`. `length` segue a API de TypeScript, enquanto `capacity` é uma extensão read-only do tyrus que expõe armazenamento nativo reservado.

## Métodos Funcionais

```tyrus
const values: i32[] = [1, 2, 3, 4];
const doubled: i32[] = values.map(value => value * 2);
const selected: i32[] = doubled.filter((value, index) => value > (index as i32));
const total: i32 = selected.reduce((sum, value) => sum + value, 0);
const found: i32? = selected.find(value => value === 8);
const expanded: i32[] = values.flatMap(value => [value, value * 10]);
```

Callbacks executam de forma síncrona por uma ABI de closure nativa tipada. Índices de callback são `usize`. `find` e `findLast` retornam `T?`; variantes de índice retornam `-1` como `i64` quando nenhum elemento casa.

## Tuplas

```tyrus
const point: [f64, f64] = [3.0, 4.0];
const [x, y] = point;
const pair: [i32, string] = [1, "one"];
```

Tuplas fazem lowering para structs nativas, não arrays JavaScript. Índices de tupla devem ser literais inteiros, então acesso fora do range é erro de compilação.

## Record, Set e Map

```tyrus
let stock: Record<string, i32> = { apples: 3, pears: 5 };
stock["bananas"] = 12;
console.log(stock["oranges"] ?? 0);

let seen: Set<i32> = new Set([1, 2, 2, 3]);
seen.add(4);

let scores: Map<string, i32> = new Map<string, i32>();
scores.set("ada", 10);
console.log(scores.get("ada") ?? 0);
```

`Record<string, T>` aberto é um hash map em runtime e lookups retornam `T?`. `Set<T>` e `Map<K, V>` preservam ordem de inserção e suportam APIs parecidas com JavaScript apoiadas por estruturas hash nativas.
