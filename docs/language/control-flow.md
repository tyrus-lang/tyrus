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

## Exhaustive Control Flow

The checker validates return paths and rejects functions with non-void returns that can fall through without returning a value.
