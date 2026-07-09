---
title: Pattern Matching
description: match expressions, guarded arms, wildcard arms, switch statements, union narrowing, and exhaustiveness.
---

# Pattern Matching

`match` is a native rsts control-flow form. It is intentionally different from TypeScript, which has no built-in pattern matching syntax.

## Match over Unions

```rsts
type Result =
    | { tag: "success"; data: string }
    | { tag: "error"; code: i32; message: string };

const res: Result = { tag: "error", code: 404, message: "Not Found" };

match (res) {
    when ({ tag: "success", data }) => {
        console.log(`Data: ${data}`);
    }
    when ({ tag: "error", code, message }) if (code === 404) => {
        console.log(`Error specific 404: ${message}`);
    }
    when ({ tag: "error", message }) => {
        console.log(`Other error: ${message}`);
    }
    _ => {
        console.log("Unknown result");
    }
}
```

Supported patterns include literal matches, wildcard `_`, capture bindings, guarded arms and object destructuring with literal field matching. Array patterns are parsed but currently rejected until array-pattern codegen is implemented.

## Exhaustiveness

For closed subjects such as enum, boolean, literal union and tagged union values, `match` should cover every variant or include `_`. Unreachable arms are reported as warnings.

## Switch

```rsts
const name: string = "bob";

switch (name) {
    case "alice": { console.log("alice"); }
    case "bob": { console.log("bob"); }
    default: { console.log("unknown"); }
}
```

`switch` matches literal cases. `match` is preferred when destructuring, narrowing or exhaustiveness matters.
