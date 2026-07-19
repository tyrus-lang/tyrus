---
title: Funciones, Closures y Generics
description: Arrow functions, valores de función, closures, funciones genéricas, constraints y monomorfización.
---

# Funciones, Closures y Generics

tyrus usa arrow functions estilo TypeScript y valores de función nativos.

## Funciones

```tyrus
const add = (left: i32, right: i32): i32 => {
    return left + right;
};

const double = (n: i32): i32 => n * 2;

const greet = (name: string): void => {
    console.log("hello");
    console.log(name); // "name value"
};
```

Las firmas de función incluyen tipos de parámetros y retorno. Los cuerpos de expresión retornan implícitamente. Una función non-`void` debe retornar un valor en todo camino alcanzable.

## Valores de Función

```tyrus
const double: (i32) => i32 = (value: i32): i32 => value * 2;
const result: i32 = double(21);
```

Los valores de función pueden almacenarse y llamarse. Pueden capturar valores léxicos, sujetos a reglas de ownership y lifetime.

Una función nombrada es en sí misma un valor de primera clase: puede pasarse como argumento, asignarse a otro binding y usarse como callback de array. Un `const nombre = (…) => …` en el nivel superior declara una función nombrada, así que lo mismo aplica a ella.

```tyrus
const double = (value: i32): i32 => value * 2;
const apply = (f: (i32) => i32, v: i32): i32 => f(v);

console.log(apply(double, 21)); // passed as an argument

const numbers: i32[] = [1, 2, 3];
const doubled: i32[] = numbers.map(double); // used as a callback
```

Una función también puede devolver una función. El valor devuelto conserva su tipo de función, por lo que el binding que lo recibe sigue siendo invocable sin anotación.

```tyrus
const makeAdder = (base: i32): (value: i32) => i32 => {
    return (value: i32): i32 => base + value;
};

const add5 = makeAdder(5); // inferred as `(i32) => i32`
console.log(add5(3)); // 8
```

La función devuelta también puede llamarse directamente, sin un binding intermedio. El callee pasa a ser una expresión, y no un nombre, así que no lleva una firma que consultar: su tipo es el contrato completo, y llamar algo que no es un valor de función da `E0618` con el rango en el callee.

<!-- @include: ../../.fragments/language/functions-generics/immediate-call.md -->

::: warning La captura de dos niveles aún no está soportada
Una closure que captura un binding de dos niveles arriba, como en `(a) => (b) => (c) => a + b + c`, es rechazada por la closure conversion. `tyrus check` hoy la acepta y la generación de código falla después, así que el fallo aparece en el build y no en la comprobación.
:::


## Parámetros Mutables

```tyrus
const increment = (mut n: i32): i32 => {
    n += 1;
    return n;
};
```

`mut` permite reasignación dentro del cuerpo de la función sin volver mutable el binding del llamador.

## Parámetros Rest

```tyrus
const sum = (...values: i32[]): i32 => {
    let total: i32 = 0;

    for (const value of values) {
        total += value;
    }

    return total;
};

const numbers: i32[] = [1, 2, 3];
console.log(sum(1, 2, 3));   // individual arguments
console.log(sum(...numbers)); // spread of an array
console.log(sum());          // no arguments
```

Un parámetro rest (`...nombre: T[]`) debe ser el último parámetro y recolecta los argumentos finales en un array. Acepta argumentos individuales, un `...spread` de un array existente, ningún argumento, y cualquier combinación junto a parámetros fijos iniciales. Los argumentos individuales se comprueban contra el tipo del elemento; un argumento spread se comprueba contra el tipo del array completo.

## Closures

```tyrus
const factor: i32 = 3;
const offset: i32 = 2;
const transform: (i32) => i32 = (value: i32): i32 => value * factor + offset;
console.log(transform(10)); // 32
```

Los valores de función usan una representación nativa de closure con puntero de función y puntero de entorno. Callbacks síncronos de arrays funcionales pueden capturar valores léxicos sin transferir ownership del recurso capturado.

## Generics

```tyrus
const identity = <T>(value: T): T => value;
const first = <T extends string>(value: T): T => value;

const number: i32 = identity<i32>(42);
const message: string = identity("tyrus");
const constrained: string = first("native");
```

Las funciones genéricas usan monomorfización nativa: el compilador emite una especialización LLVM por combinación concreta de tipos. La sustitución genérica funciona en arrays, referencias, opcionales y tipos de función.
