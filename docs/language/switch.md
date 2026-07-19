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
        break;
    }
    case "operator": {
        console.log("limited access");
        break;
    }
    default: {
        console.log("read-only access");
    }
}
```

::: tip Use switch for simple dispatch
Use `switch` when the subject is a primitive value and each branch is a literal equality check.
:::

## Fallthrough and Break

As in TypeScript, execution falls through from a matched case into each following body. Use `break` to exit the nearest `switch` (or loop). Omitting it is useful when multiple cases share behavior:

```tyrus
switch (role) {
    case "admin": {
        console.log("privileged");
    }
    case "operator": {
        console.log("authenticated");
        break;
    }
    default: {
        console.log("anonymous");
    }
}
```

With `"admin"`, this prints both `privileged` and `authenticated`. `continue` inside a `switch` still advances the nearest enclosing loop. Unlike `switch`, [`match`](./pattern-matching.md) never falls through.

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

```text
error[E0003]: duplicate match case
  --> src/main.tyr:4:10
   |
 2 |     case "admin": {
   |          ^^^^^^^ first use here
 4 |     case "admin": { // [!code error]
   |          ^^^^^^^ duplicate case
   |
help: remove the duplicate case or use a different value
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
        break;
    }
    case PaymentStatus.Paid: {
        console.log("paid");
        break;
    }
    case PaymentStatus.Refused: {
        console.log("refused");
        break;
    }
}
```

::: warning Match patterns are not enum members
A `match` pattern is a wildcard, a binding, an object pattern, or a literal. An enum member such as `PaymentStatus.Paid` is not a pattern, so dispatch over an enum with `switch` and keep `match` for tagged unions and guarded arms.
:::
