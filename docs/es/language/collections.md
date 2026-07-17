---
title: Colecciones
description: Arrays, tuplas, Record, Set, Map, métodos funcionales, ordenación, flattening y comportamiento nativo de colecciones.
---

# Colecciones

Las colecciones en tyrus mantienen sintaxis TypeScript-like mientras usan layouts de memoria nativos y tipos estáticos.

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

Tanto `T[]` como `Array<T>` son aceptados. Lecturas y escrituras indexadas hacen bounds checks en runtime. Los métodos mutables exigen receiver `let`. `length` sigue la API de TypeScript, mientras `capacity` es una extensión read-only de tyrus que expone almacenamiento nativo reservado.

## Métodos Funcionales

```tyrus
const values: i32[] = [1, 2, 3, 4];
const doubled: i32[] = values.map(value => value * 2);
const selected: i32[] = doubled.filter((value, index) => value > (index as i32));
const total: i32 = selected.reduce((sum, value) => sum + value, 0);
const found: i32? = selected.find(value => value === 8);
const expanded: i32[] = values.flatMap(value => [value, value * 10]);
```

Los callbacks ejecutan de forma síncrona mediante una ABI de closure nativa tipada. Los índices de callback son `usize`. `find` y `findLast` retornan `T?`; las variantes de índice retornan `-1` como `i64` cuando ningún elemento coincide.

## Tuplas

```tyrus
const point: [f64, f64] = [3.0, 4.0];
const [x, y] = point;
const pair: [i32, string] = [1, "one"];
```

Las tuplas hacen lowering a structs nativas, no arrays JavaScript. Los índices de tupla deben ser literales enteros, así que el acceso fuera del rango es error de compilación.

## Record, Set y Map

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

`Record<string, T>` abierto es un hash map en runtime y los lookups retornan `T?`. `Set<T>` y `Map<K, V>` preservan orden de inserción y soportan APIs parecidas a JavaScript respaldadas por estructuras hash nativas.
