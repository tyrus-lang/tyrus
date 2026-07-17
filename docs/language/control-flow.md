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
    console.log(index);
    index += 1;
}
```

## do...while

```tyrus
let attempts: u32 = 0;

do {
    attempts += 1;
    console.log(attempts);
} while (attempts < 3);
```

`do...while` runs the body at least once.

## Classic for

```tyrus
for (let index: u32 = 0; index < 3; index += 1) {
    console.log(index);
}
```

## for...of

```tyrus
const names: string[] = ["Ada", "Grace", "Linus"];

for (const name of names) {
    console.log(name);
}
```

Use `for...of` for arrays and iterable runtime values. The binding may destructure each element with an array/tuple pattern `[a, b]` or an object pattern `{ x, y }`, which pairs well with a `Map`'s `[key, value]` entries.

```tyrus
const pairs: [i32, i32][] = [[1, 2], [3, 4]];
for (const [a, b] of pairs) {
    console.log(a + b);
}

const scores = new Map<string, i32>();
scores.set("ada", 1);
for (const [name, score] of scores.entries()) {
    console.log(name, score);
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
    console.log(key);
}
```

`for...in` iterates over the field names of an object. An array is not an object type, so reach for `keys()` with `for...of` when the index is the value you need; array indexes are `usize` in the native collection API.

```tyrus
const labels: string[] = ["zero", "one"];

for (const index of labels.keys()) {
    console.log(index);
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

    console.log(index);
}
```

`break` and `continue` act on the nearest enclosing loop. `continue` also works from inside a `switch` or `match` that sits in a loop, because it skips to the next iteration. `break`, however, is rejected inside a `switch`/`match` case (`E0269`): cases do not fall through, so a `break` there is never needed, and letting it silently exit the surrounding loop would be surprising. Using either outside every loop is an error (`E0268`).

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
