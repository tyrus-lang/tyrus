---
title: Ownership and Borrowing
description: Move semantics, Copy values, immutable and mutable borrows, lifetimes, nullable values, and deferred initialization.
---

# Ownership and Borrowing

tyrus keeps TypeScript-like syntax but enforces Rust-inspired ownership rules at compile time.

## Move and Copy

Non-Copy values such as `string` move on assignment. The original binding becomes invalid after the move.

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

Primitive values such as `i32`, `i64`, `f32`, `f64`, and `boolean` are Copy and remain usable after assignment.

```tyrus
const score: i32 = 10;
const backup: i32 = score;
console.log(score); // 10
console.log(backup); // 10
```

Function calls pass read-only arguments without consuming ordinary non-Copy caller bindings, keeping common APIs close to TypeScript. Explicit references are available when an API needs to expose borrowing.

## Borrowing

```tyrus
const original: string = "tyrus";
const borrowed: &string = &original;
console.log(borrowed); // "tyrus"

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
const fallback: string = nickname ?? "anonymous"; // "anonymous"

if (nickname) {
    const present: string = nickname;
    console.log(present); // "nickname value"
}
```

Forced unwrap (`value!`) is intentionally discouraged and diagnosed by language tooling; prefer explicit narrowing or fallback values.

## Deferred Initialization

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

The compiler runs definite-assignment analysis and rejects reading a `let x: T;` binding before every path assigns it. `const` bindings must be initialized where they are declared.
