---
title: Colecciones
description: Arrays, tuplas, Record, Set, Map, métodos funcionales, ordenación, flattening y comportamiento nativo de colecciones.
---

# Colecciones

Las colecciones en tyrus mantienen sintaxis similar a TypeScript mientras usan layouts de memoria nativos y tipos estáticos.

## Arrays

```tyrus
const names: string[] = ["Ada", "Linus"];
const first: string = names[0];              // "Ada"
const count: usize = names.length;           // 2

let statuses: Array<i32> = [200, 201];
statuses[1] = 204;                           // [200, 204]
statuses.push(202);                          // [200, 204, 202]

const successful: boolean = statuses.includes(200);  // true
const page: i32[] = statuses.slice(0, 2);            // [200, 204]
const immutableReverse: i32[] = statuses.toReversed(); // [202, 204, 200]
```

Tanto `T[]` como `Array<T>` son aceptados. Las lecturas y escrituras indexadas realizan comprobaciones de límites en runtime. Los métodos mutantes requieren un receptor `let`. `length` sigue la API de TypeScript, mientras que `capacity` es una extensión de solo lectura de tyrus que expone almacenamiento nativo reservado.

::: warning Los métodos mutantes requieren `let`
Un array `const` es profundamente inmutable. Llamar a `push`, `sort`, `reverse` u otros métodos mutantes en un array `const` es un error de compilación.
:::

```tyrus
const fixed: i32[] = [1, 2, 3];
fixed.push(4); // [!code error]
```

```text
error[E0596]: cannot borrow `fixed` as mutable, as it is not declared as mutable
  --> src/main.tyr:2:1
   |
 1 | const fixed: i32[] = [1, 2, 3];
   |         ----- help: change this to `let`
 2 | fixed.push(4);
   | ^^^^^ cannot borrow as mutable
   |
help: calling a mutating method on a `const` value is not allowed
```

## Métodos Funcionales

### map

```tyrus
const prices: f64[] = [9.99, 19.99, 29.99];
const withTax: f64[] = prices.map(price => price * 1.08);
// [10.7892, 21.5892, 32.3892]
```

### filter

```tyrus
const scores: i32[] = [85, 42, 91, 38, 76, 55];
const passing: i32[] = scores.filter(score => score >= 60);
// [85, 91, 76]
```

### reduce

```tyrus
const values: i32[] = [10, 20, 30, 40];
const total: i32 = values.reduce((sum, value) => sum + value, 0);
// 100
```

### reduceRight

```tyrus
const letters: string[] = ["a", "b", "c", "d"];
const reversed: string = letters.reduceRight((acc, letter) => acc + letter, "");
// "dcba"
```

### find

```tyrus
const users: string[] = ["Ada", "Grace", "Linus", "Margaret"];
const match: string? = users.find(name => name.startsWith("G"));
// "Grace"
```

### findLast

```tyrus
const numbers: i32[] = [1, 3, 5, 3, 7];
const last: i32? = numbers.findLast(n => n === 3);
// 5... no — 3
```

### findIndex

```tyrus
const items: string[] = ["apple", "banana", "cherry"];
const index: i64 = items.findIndex(item => item === "banana");
// 1
```

### findLastIndex

```tyrus
const duplicates: i32[] = [1, 2, 3, 2, 1];
const lastIdx: i64 = duplicates.findLastIndex(n => n === 2);
// 3
```

### some

```tyrus
const ages: i32[] = [15, 22, 17, 30];
const hasMinor: boolean = ages.some(age => age < 18);
// true
```

### every

```tyrus
const temperatures: f64[] = [36.5, 37.0, 36.8];
const allNormal: boolean = temperatures.every(t => t >= 36.0 && t <= 37.5);
// true
```

### forEach

```tyrus
const colors: string[] = ["red", "green", "blue"];
colors.forEach(color => console.log(color));
// red
// green
// blue
```

### flat

```tyrus
const matrix: i32[][] = [[1, 2], [3, 4], [5]];
const flat: i32[] = matrix.flat();
// [1, 2, 3, 4, 5]
```

### flatMap

```tyrus
const sentences: string[] = ["hello world", "goodbye moon"];
const words: string[] = sentences.flatMap(sentence => sentence.split(" "));
// ["hello", "world", "goodbye", "moon"]
```

### sort

```tyrus
let numbers: i32[] = [42, 8, 15, 23, 4];
numbers.sort((left, right) => left - right);
// [4, 8, 15, 23, 42]
```

### toSorted

```tyrus
const original: i32[] = [42, 8, 15, 23, 4];
const sorted: i32[] = original.toSorted((left, right) => left - right);
// [4, 8, 15, 23, 42]
// original is unchanged
```

### toReversed

```tyrus
const days: string[] = ["Mon", "Tue", "Wed"];
const reversed: string[] = days.toReversed();
// ["Wed", "Tue", "Mon"]
// days is unchanged
```

### reverse

```tyrus
let stack: i32[] = [1, 2, 3];
stack.reverse();
// [3, 2, 1]
```

### slice

```tyrus
const letters: string[] = ["a", "b", "c", "d", "e"];
const middle: string[] = letters.slice(1, 4);
// ["b", "c", "d"]
```

### concat

```tyrus
const front: i32[] = [1, 2];
const back: i32[] = [3, 4];
const merged: i32[] = front.concat(back);
// [1, 2, 3, 4]
```

### join

```tyrus
const parts: string[] = ["tyrus", "is", "native"];
const sentence: string = parts.join(" ");
// "tyrus is native"
```

### includes

```tyrus
const fruits: string[] = ["apple", "banana", "cherry"];
const hasBanana: boolean = fruits.includes("banana");
// true
```

### indexOf

```tyrus
const digits: i32[] = [1, 2, 3, 2, 1];
const first: i64 = digits.indexOf(2);
// 1
```

### lastIndexOf

```tyrus
const digits: i32[] = [1, 2, 3, 2, 1];
const last: i64 = digits.lastIndexOf(2);
// 3
```

### fill

```tyrus
let buffer: i32[] = [0, 0, 0, 0, 0];
buffer.fill(7);
// [7, 7, 7, 7, 7]
```

### copyWithin

```tyrus
let data: i32[] = [1, 2, 3, 4, 5];
data.copyWithin(0, 3);
// [4, 5, 3, 4, 5]
```

### at

```tyrus
const colors: string[] = ["red", "green", "blue"];
const last: string = colors.at(-1);
// "blue"
```

### keys

```tyrus
const items: string[] = ["x", "y", "z"];
for (const index of items.keys()) {
    console.log(index); // 0, 1, 2
}
```

### values

```tyrus
const items: i32[] = [10, 20, 30];
for (const value of items.values()) {
    console.log(value); // 10, 20, 30
}
```

### entries

```tyrus
const fruits: string[] = ["apple", "banana", "cherry"];
for (const [index, fruit] of fruits.entries()) {
    console.log(`${index}: ${fruit}`);
    // 0: apple
    // 1: banana
    // 2: cherry
}
```

### with

```tyrus
const colors: string[] = ["red", "green", "blue"];
const updated: string[] = colors.with(1, "yellow");
// ["red", "yellow", "blue"]
// colors is unchanged
```

### Encadenamiento

Los métodos funcionales se encadenan en pipelines de datos legibles:

```tyrus
interface Product {
    name: string;
    price: f64;
    inStock: boolean;
}

const products: Product[] = [
    { name: "Keyboard", price: 79.99, inStock: true },
    { name: "Mouse", price: 29.99, inStock: false },
    { name: "Monitor", price: 349.99, inStock: true },
    { name: "Headset", price: 59.99, inStock: true },
];

const availableNames: string[] = products
    .filter(product => product.inStock)
    .map(product => product.name);
// ["Keyboard", "Monitor", "Headset"]

const totalRevenue: f64 = products
    .filter(product => product.inStock)
    .reduce((sum, product) => sum + product.price, 0.0);
// 489.97
```

## Tuplas

```tyrus
const point: [f64, f64] = [3.0, 4.0];
const [x, y] = point;
const pair: [i32, string] = [1, "one"];
```

Las tuplas se transforman en structs nativos, no en arrays de JavaScript. Los índices de tupla deben ser literales enteros, por lo que el acceso fuera del rango es un error de compilación.

## Record, Set y Map

### Record

```tyrus
let inventory: Record<string, i32> = { apples: 3, pears: 5 };
inventory["bananas"] = 12;                   // { apples: 3, pears: 5, bananas: 12 }
const missing: i32 = inventory["oranges"] ?? 0; // 0

interface Config {
    host: string;
    port: i32;
    debug: boolean;
}

const defaults: Config = { host: "localhost", port: 8080, debug: false };
const overrides: Partial<Config> = { port: 3000 };
const config: Config = { ...defaults, ...overrides };
// { host: "localhost", port: 3000, debug: false }

const keys: string[] = Object.keys(config);
// ["host", "port", "debug"]
```

### Set

```tyrus
const uniqueTags: Set<string> = new Set(["rust", "native", "rust"]);
uniqueTags.add("fast");                      // Set { "rust", "native", "fast" }
const hasNative: boolean = uniqueTags.has("native"); // true
uniqueTags.delete("fast");                   // Set { "rust", "native" }
const count: usize = uniqueTags.size;        // 2

for (const tag of uniqueTags) {
    console.log(tag); // "rust", "native"
}
```

### Map

```tyrus
interface User {
    name: string;
    email: string;
}

const users: Map<i32, User> = new Map<i32, User>();
users.set(1, { name: "Ada", email: "ada@example.com" });
users.set(2, { name: "Grace", email: "grace@example.com" });

const first: User? = users.get(1);
console.log(first?.name ?? "unknown");       // "Ada"

const exists: boolean = users.has(2);        // true
const size: usize = users.size;              // 2

for (const [id, user] of users.entries()) {
    console.log(`${id}: ${user.name}`);
    // 1: Ada
    // 2: Grace
}
```
