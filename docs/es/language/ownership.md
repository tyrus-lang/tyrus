---
title: Ownership y Borrowing
description: Semántica de move, valores Copy, borrows inmutables y mutables, lifetimes, valores nullable e inicialización diferida.
---

# Ownership y Borrowing

tyrus mantiene sintaxis TypeScript-like, pero aplica reglas de ownership inspiradas en Rust en tiempo de compilación.

## Move y Copy

Valores non-Copy como `string` se mueven en asignación. El binding original queda inválido después del move.

```tyrus
const greeting: string = "hello";
const copy: string = greeting;
console.log(copy); // "hello"
console.log(greeting); // [!code error]
```

```text
error[E0382]: use of moved value
  --> src/main.tyr:4:19
   |
 2 | const greeting: string = "hello";
   |         -------- move occurs because `greeting` has type `string`
 3 | const copy: string = greeting;
   |                      -------- value moved here
 4 | console.log(greeting);
   |                   ^^^^^^ value used here after move
   |
help: clone the value if you need to use it again
```

Valores primitivos como `i32`, `i64`, `f32`, `f64` y `boolean` son Copy y siguen siendo utilizables después de la asignación.

```tyrus
const score: i32 = 10;
const backup: i32 = score;
console.log(score); // 10
console.log(backup); // 10
```

Las llamadas de función pasan argumentos read-only sin consumir bindings comunes non-Copy del llamador, manteniendo APIs usuales cerca de TypeScript. Las referencias explícitas están disponibles cuando una API necesita exponer borrowing.

## Borrowing

```tyrus
const original: string = "tyrus";
const borrowed: &string = &original;
console.log(borrowed); // "tyrus"

let counter: i32 = 0;
const mutable: &mut i32 = &mut counter;
```

Puedes tener muchos borrows inmutables o un borrow mutable, nunca ambos al mismo tiempo. Los borrows temporales terminan al final del statement. Los borrows almacenados siguen activos hasta que el binding sale de scope. Las referencias no pueden vivir más que el valor al que apuntan.

## Valores Nullable

tyrus no tiene `undefined`, y el código de usuario no debe usar `null` como inicializador normal. Los valores nullable usan `T?`, campos opcionales, parámetros opcionales, fronteras externas, narrowing y `??`.

```tyrus
interface Profile {
    nickname?: string;
}

const profile: Profile = {};
const nickname: string? = profile.nickname;
const fallback: string = nickname ?? "anonymous"; // "anonymous"

if (nickname) {
    const present: string = nickname;
    console.log(present); // "nickname value"
}
```

Forced unwrap (`value!`) se desalienta intencionalmente y es diagnosticado por el tooling del lenguaje; prefiere narrowing explícito o valores fallback.

## Inicialización Diferida

```tyrus
const score: i32 = 85;
let label: string;

if (score >= 90) {
    label = "A";
} else {
    label = "B";
}

console.log(label); // "B"
```

El compilador ejecuta definite-assignment analysis y rechaza leer un binding `let x: T;` antes de que todos los caminos lo asignen. Los bindings `const` deben inicializarse donde se declaran.
