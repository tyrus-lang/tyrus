---
title: Control Flow
description: Conditionals, loops, switch, match, return, throw, and try/catch/finally in tyrus.
---

# Control Flow

tyrus supports familiar statement forms for branching, looping, and early exits. The syntax is TypeScript-like, while the checker validates initialization, ownership, and return paths.

## Conditionals

```tyrus
if (enabled) {
    console.log("enabled");
} else if (fallback) {
    console.log("fallback");
} else {
    console.log("disabled");
}
```

The condition is a `boolean`, or a `T?` used as a presence test: an optional is truthy when it holds a value. The same applies to `while`, `for`, the ternary `? :`, `&&`, `||`, and `!`. In the branch where the optional is known present — an `if` body, the truthy side of a ternary, or the right side of `&&` — it narrows to its non-optional type.

## Conditions and short-circuit statements

```tyrus
const user: User? = find();

// Ternary and `&&` narrow the optional to its present type in the truthy branch.
const label: string = user ? user.name : "anonymous";
const isAda: boolean = user && user.name === "Ada";

// A logical expression statement runs the right side for its side effect.
const enabled: boolean = ready();
enabled && notify();
invalid() || abort();
```

`cond && effect();` and `cond || effect();` are also valid statements: they run the right side for its short-circuit side effect, so the right side may return `void`.

## while

```tyrus
let index: u32 = 0;

while (index < 3) {
    console.log(index); // 0, 1, 2
    index += 1;
}
```

## do...while

```tyrus
let attempts: u32 = 0;

do {
    attempts += 1;
    console.log(attempts); // 1, 2, 3
} while (attempts < 3);
```

`do...while` runs the body at least once.

## Classic for

```tyrus
for (let index: u32 = 0; index < 3; index += 1) {
    console.log(index); // 0, 1, 2
}
```

## for...of

```tyrus
const names: string[] = ["Ada", "Grace", "Linus"];

for (const name of names) {
    console.log(name); // "Ada", "Grace", "Linus"
}
```

Use `for...of` for arrays and iterable runtime values. The binding may destructure each element with an array/tuple pattern `[a, b]` or an object pattern `{ x, y }`, which pairs well with a `Map`'s `[key, value]` entries.

```tyrus
const pairs: [i32, i32][] = [[1, 2], [3, 4]];
for (const [left, right] of pairs) {
    console.log(left + right); // 3, 7
}

const scores = new Map<string, i32>();
scores.set("ada", 1);
for (const [name, score] of scores.entries()) {
    console.log(name, score); // "ada" 1
}
```


## for...in

```tyrus
interface Config {
    host: string;
    port: i32;
}

const config: Config = { host: "localhost", port: 8080 };

for (const key in config) {
    console.log(key); // "host", "port"
}
```

`for...in` iterates over the field names of an object. An array is not an object type, so reach for `keys()` with `for...of` when the index is the value you need; array indexes are `usize` in the native collection API.

```tyrus
const labels: string[] = ["zero", "one"];

for (const index of labels.keys()) {
    console.log(index); // 0, 1
}
```

## break and continue

```tyrus
for (let index: u32 = 0; index < 10; index += 1) {
    if (index === 2) {
        continue;
    }

    if (index === 5) {
        break;
    }

    console.log(index); // 0, 1, 3, 4
}
```

`break` exits the nearest enclosing loop or `switch`. `continue` advances the nearest enclosing loop and also works from inside a nested `switch` or `match`. A `match` arm never falls through and rejects a `break` that could otherwise target an outer control structure (`E0269`). A `break` outside every loop and `switch`, or a `continue` outside every loop, is an error (`E0268`).

## return

```tyrus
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

```tyrus
try {
    run();
} catch (error: string) {
    console.error(error);
} finally {
    cleanup();
}
```

The `finally` block runs before control leaves `try` or `catch`, including through `return`, `throw`, `break`, or `continue`.

::: warning Avoid unsafe finally flow
Returning, throwing, breaking, or continuing from `finally` can override the original control flow and is reported by lint rules.
:::
