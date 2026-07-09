---
title: Switch
description: Literal switch statements, defaults, duplicate-case diagnostics, and when to prefer match.
---

# Switch

`switch` is the familiar TypeScript-like control-flow statement for comparing one subject against literal cases.

```rsts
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

```rsts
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

Use [`match`](./pattern-matching.md) when the branch needs destructuring, guarded arms, or exhaustiveness over a closed set.

```rsts
enum PaymentStatus {
    Pending,
    Paid,
    Refused,
}

match (status) {
    when (PaymentStatus.Pending) => console.log("pending");
    when (PaymentStatus.Paid) => console.log("paid");
    when (PaymentStatus.Refused) => console.log("refused");
}
```

::: warning Exhaustiveness
`switch` is not the main exhaustiveness tool. Prefer `match` for enums, literal unions, tagged unions, and other closed domains.
:::
