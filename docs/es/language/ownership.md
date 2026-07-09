---
title: Ownership y Borrowing
description: Semántica de move, valores Copy, borrows inmutables y mutables, lifetimes, valores nullable e inicialización diferida.
---

# Ownership y Borrowing

rsts mantiene sintaxis TypeScript-like, pero aplica reglas de ownership inspiradas en Rust en tiempo de compilación.

## Move y Copy

Valores non-Copy como `string` se mueven en asignación. El binding original queda inválido después del move.

```rsts
const a: string = "hello";
const b: string = a;
console.log(b);
// console.log(a); // error: use of moved value
```

Valores primitivos como `i32`, `i64`, `f32`, `f64` y `boolean` son Copy y siguen siendo utilizables después de la asignación.

```rsts
const x: i32 = 10;
const y: i32 = x;
console.log(x);
console.log(y);
```

Las llamadas de función pasan argumentos read-only sin consumir bindings comunes non-Copy del llamador, manteniendo APIs usuales cerca de TypeScript. Las referencias explícitas están disponibles cuando una API necesita exponer borrowing.

## Borrowing

```rsts
const name: string = "rsts";
const borrowed: &string = &name;
console.log(borrowed);

let counter: i32 = 0;
const mutable: &mut i32 = &mut counter;
```

Puedes tener muchos borrows inmutables o un borrow mutable, nunca ambos al mismo tiempo. Los borrows temporales terminan al final del statement. Los borrows almacenados siguen activos hasta que el binding sale de scope. Las referencias no pueden vivir más que el valor al que apuntan.

## Valores Nullable

rsts no tiene `undefined`, y el código de usuario no debe usar `null` como inicializador normal. Los valores nullable usan `T?`, campos opcionales, parámetros opcionales, fronteras externas, narrowing y `??`.

```rsts
interface Profile {
    nickname?: string;
}

const profile: Profile = {};
const nickname: string? = profile.nickname;
const label: string = nickname ?? "anonymous";

if (nickname) {
    const present: string = nickname;
    console.log(present);
}
```

Forced unwrap (`value!`) se desalienta intencionalmente y es diagnosticado por el tooling del lenguaje; prefiere narrowing explícito o valores fallback.

## Inicialización Diferida

```rsts
let label: string;

if (score >= 90) {
    label = "A";
} else {
    label = "B";
}

console.log(label);
```

El compilador ejecuta definite-assignment analysis y rechaza leer un binding `let x: T;` antes de que todos los caminos lo asignen. Los bindings `const` deben inicializarse donde se declaran.
