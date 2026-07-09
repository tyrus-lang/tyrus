---
title: Control Flow
description: Overview of conditionals, loops, switch, match, return, throw, and try/catch/finally in rsts.
---

# Control Flow

rsts supports familiar statement forms for branching, looping, and early exits.

## Conditionals

```rsts
if (enabled) {
    console.log("enabled");
} else {
    console.log("disabled");
}
```

## Loops

```rsts
for (const item of items) {
    console.log(item);
}
```

Looping forms follow familiar JavaScript and TypeScript shapes where supported by the compiler. Prefer small, explicit loops when documenting examples for v0.1.0.

## Exhaustive Control Flow

The checker validates return paths and rejects functions with non-void returns that can fall through without returning a value.

```rsts
function label(enabled: boolean): string {
    if (enabled) {
        return "enabled";
    }

    return "disabled";
}
```

## Experimental Areas

`throw`, `try`, `catch`, `finally`, and richer exhaustive matching are part of the language direction, but this page should only document stable behavior once the parser, checker, runtime behavior, and diagnostics are all implemented.
