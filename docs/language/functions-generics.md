---
title: Functions, Closures, and Generics
description: Arrow functions, function values, closures, generic functions, constraints, and monomorphization.
---

# Functions, Closures, and Generics

tyrus uses TypeScript-style arrow functions and native function values.

## Functions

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

Function signatures include parameter and return types. Expression bodies return implicitly. A non-`void` function must return a value on every reachable path.

## Function Values

```tyrus
const double: (i32) => i32 = (value: i32): i32 => value * 2;
const result: i32 = double(21);
```

Function values can be stored and called. They may capture lexical values, subject to ownership and lifetime rules.

A named function is itself a first-class value: it can be passed as an argument, aliased to another binding, and used as an array callback. A top-level `const name = (…) => …` declares a named function, so the same applies to it.

```tyrus
const double = (value: i32): i32 => value * 2;
const apply = (f: (i32) => i32, v: i32): i32 => f(v);

console.log(apply(double, 21)); // passed as an argument

const numbers: i32[] = [1, 2, 3];
const doubled: i32[] = numbers.map(double); // used as a callback
```

A function can also return a function. The returned value keeps its function type, so a binding that receives it stays callable without an annotation.

```tyrus
const makeAdder = (base: i32): (value: i32) => i32 => {
    return (value: i32): i32 => base + value;
};

const add5 = makeAdder(5); // inferred as `(i32) => i32`
console.log(add5(3)); // 8
```

The returned function can also be called directly, without a binding in between. The callee is then an expression rather than a name, so it carries no signature to look up: its type is the whole contract, and calling something that is not a function value is `E0618` with the range on the callee.

<!-- @include: ../.fragments/language/functions-generics/immediate-call.md -->

::: warning Capture across two levels is not supported yet
A closure that captures a binding from two levels out, as in `(a) => (b) => (c) => a + b + c`, is rejected by closure conversion. `tyrus check` currently accepts it and code generation then fails, so the failure surfaces at build time rather than during checking.
:::


## Mutable Parameters

```tyrus
const increment = (mut n: i32): i32 => {
    n += 1;
    return n;
};
```

`mut` allows reassignment inside the function body without making the caller binding mutable.

## Rest Parameters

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

A rest parameter (`...name: T[]`) must be the last parameter and collects the trailing arguments into an array. It accepts individual arguments, a `...spread` of an existing array, no arguments at all, and any combination alongside leading fixed parameters. Individual arguments are checked against the element type; a spread argument is checked against the whole array type.

## Closures

```tyrus
const factor: i32 = 3;
const offset: i32 = 2;
const transform: (i32) => i32 = (value: i32): i32 => value * factor + offset;
console.log(transform(10)); // 32
```

Function values use a native closure representation with a function pointer and an environment pointer. Synchronous functional-array callbacks can capture lexical values without transferring ownership of the captured resource.

## Generics

```tyrus
const identity = <T>(value: T): T => value;
const first = <T extends string>(value: T): T => value;

const number: i32 = identity<i32>(42);
const message: string = identity("tyrus");
const constrained: string = first("native");
```

Generic functions use native monomorphization: the compiler emits one LLVM specialization per concrete type combination. Generic substitution works through arrays, references, optionals and function types.
