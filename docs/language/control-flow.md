---
title: Control Flow
description: Conditionals, loops, switch, match, return, throw, and try/catch/finally in rsts.
---

# Control Flow

rsts supports familiar statement forms for branching, looping, and early exits. The syntax is TypeScript-like, while the checker validates initialization, ownership, and return paths.

## Conditionals

```rsts
if (enabled) {
    console.log("enabled");
} else if (fallback) {
    console.log("fallback");
} else {
    console.log("disabled");
}
```

The condition must be `boolean`.

## while

```rsts
let index: u32 = 0;

while (index < 3) {
    console.log(index);
    index += 1;
}
```

## do...while

```rsts
let attempts: u32 = 0;

do {
    attempts += 1;
    console.log(attempts);
} while (attempts < 3);
```

`do...while` runs the body at least once.

## Classic for

```rsts
for (let index: u32 = 0; index < 3; index += 1) {
    console.log(index);
}
```

## for...of

```rsts
const names: string[] = ["Ada", "Grace", "Linus"];

for (const name of names) {
    console.log(name);
}
```

Use `for...of` for arrays and iterable runtime values.

## for...in

```rsts
interface Config {
    host: string;
    port: i32;
}

const config: Config = { host: "localhost", port: 8080 };

for (const key in config) {
    console.log(key);
}
```

`for...in` iterates over the field names of an object. An array is not an object type, so reach for `keys()` with `for...of` when the index is the value you need; array indexes are `usize` in the native collection API.

```rsts
const labels: string[] = ["zero", "one"];

for (const index of labels.keys()) {
    console.log(index);
}
```

## break and continue

```rsts
for (let index: u32 = 0; index < 10; index += 1) {
    if (index === 2) {
        continue;
    }

    if (index === 5) {
        break;
    }

    console.log(index);
}
```

`break` and `continue` act on the nearest enclosing loop. `continue` also works from inside a `switch` or `match` that sits in a loop, because it skips to the next iteration. `break`, however, is rejected inside a `switch`/`match` case (`E0269`): cases do not fall through, so a `break` there is never needed, and letting it silently exit the surrounding loop would be surprising. Using either outside every loop is an error (`E0268`).

## return

```rsts
function label(enabled: boolean): string {
    if (enabled) {
        return "enabled";
    }

    return "disabled";
}
```

The checker rejects functions with non-`void` returns that can fall through without returning a value.

## switch and match

Use [`switch`](./switch.md) for literal dispatch over primitive values. Use [`match`](./pattern-matching.md) for destructuring, narrowing, and exhaustiveness over closed domains.

## throw and try/catch/finally

```rsts
try {
    run();
} catch (error: string) {
    console.error(error);
} finally {
    cleanup();
}
```

::: warning Avoid unsafe finally flow
Returning, throwing, breaking, or continuing from `finally` can override the original control flow and is reported by lint rules.
:::
