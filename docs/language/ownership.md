---
title: Ownership and Borrowing
description: Move semantics, Copy values, immutable and mutable borrows, lifetimes, nullable values, and deferred initialization.
---

# Ownership and Borrowing

tyrus keeps TypeScript-like syntax but enforces Rust-inspired ownership rules at compile time.

## Move and Copy

Non-Copy values such as `string` move on assignment. The original binding becomes invalid after the move.

```tyrus
const a: string = "hello";
const b: string = a;
console.log(b);
// console.log(a); // error: use of moved value
```

Primitive values such as `i32`, `i64`, `f32`, `f64`, and `boolean` are Copy and remain usable after assignment.

```tyrus
const x: i32 = 10;
const y: i32 = x;
console.log(x);
console.log(y);
```

Function calls pass read-only arguments without consuming ordinary non-Copy caller bindings, keeping common APIs close to TypeScript. Explicit references are available when an API needs to expose borrowing.

## Borrowing

```tyrus
const name: string = "tyrus";
const borrowed: &string = &name;
console.log(borrowed);

let counter: i32 = 0;
const mutable: &mut i32 = &mut counter;
```

You may have many immutable borrows or one mutable borrow, never both at the same time. Temporary borrows end at the end of the statement. Stored borrows remain active until the binding leaves scope. References cannot outlive the value they point to.

## Nullable Values

tyrus has no `undefined`, and user code should not use `null` as a normal initializer. Nullable values use `T?`, optional fields, optional parameters, external boundaries, narrowing and `??`.

```tyrus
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

Forced unwrap (`value!`) is intentionally discouraged and diagnosed by language tooling; prefer explicit narrowing or fallback values.

## Deferred Initialization

```tyrus
let label: string;

if (score >= 90) {
    label = "A";
} else {
    label = "B";
}

console.log(label);
```

The compiler runs definite-assignment analysis and rejects reading a `let x: T;` binding before every path assigns it. `const` bindings must be initialized where they are declared.
