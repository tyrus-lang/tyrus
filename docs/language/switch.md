---
title: Switch
description: Literal switch statements, defaults, duplicate-case diagnostics, and when to prefer match.
---

# Switch

`switch` is the familiar TypeScript-like control-flow statement for comparing one subject against literal cases.

```tyrus
const role: string = "admin";

switch (role) {
    case "admin": {
        console.log("full access");
    }
    case "operator": {
        console.log("limited access");
    }
    default: {
        console.log("read-only access");
    }
}
```

::: tip Use switch for simple dispatch
Use `switch` when the subject is a primitive value and each branch is a literal equality check.
:::

## Duplicate Cases

The linter reports repeated cases because the second branch is unreachable.

```tyrus
switch (role) {
    case "admin": {
        console.log("first");
    }
    case "admin": { // [!code error]
        console.log("duplicate");
    }
}
```

## Switch vs Match

Use [`match`](./pattern-matching.md) when the branch needs destructuring, guarded arms, or narrowing over a tagged union. Use `switch` to dispatch over an enum or a literal value.

```tyrus
enum PaymentStatus {
    Pending,
    Paid,
    Refused,
}

const status: PaymentStatus = PaymentStatus.Paid;

switch (status) {
    case PaymentStatus.Pending: {
        console.log("pending");
    }
    case PaymentStatus.Paid: {
        console.log("paid");
    }
    case PaymentStatus.Refused: {
        console.log("refused");
    }
}
```

::: warning Match patterns are not enum members
A `match` pattern is a wildcard, a binding, an object pattern, or a literal. An enum member such as `PaymentStatus.Paid` is not a pattern, so dispatch over an enum with `switch` and keep `match` for tagged unions and guarded arms.
:::
