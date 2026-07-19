---
title: Async and Await
description: Async functions, await expressions, Promise<T>, combinators, and cooperative cancellation in tyrus.
---

# Async and Await

tyrus supports executable `async` functions, `await` expressions, native `Promise<T>` values, and structured rejection handling.

## Async Functions

Declare an async function with the `async` keyword. It returns a `Promise<T>` that resolves to the inner type.

```tyrus
async function fetchUser(): Promise<string> {
    return "Ada";
}

async function main(): Promise<void> {
    const name: string = await fetchUser();
    console.log(name); // "Ada"
}
```

A `void` async function returns `Promise<void>` and does not carry a payload.

```tyrus
async function logMessage(message: string): Promise<void> {
    console.log(message); // "hello from tyrus"
}

async function main(): Promise<void> {
    await logMessage("hello from tyrus");
}
```

## Top-Level Await

A parameterless `async function main(): Promise<void>` can suspend at multiple top-level `await` statements.

```tyrus
async function fetchConfig(): Promise<string> {
    return "config-data";
}

async function main(): Promise<void> {
    console.log("loading config...");
    const config: string = await fetchConfig();
    console.log(config); // "config-data"

    console.log("loading user...");
    const user: string = await fetchUser();
    console.log(user); // "Ada"
}
```

## Arrow Async Functions

Async arrow functions follow the same syntax.

```tyrus
const fetchData = async (): Promise<i32> => {
    return 42;
};

async function main(): Promise<void> {
    const value: i32 = await fetchData();
    console.log(value); // 42
}
```

## Error Handling

Use `try`/`catch`/`finally` to handle async rejections.

```tyrus
async function riskyOperation(): Promise<string> {
    const error: Error = { message: "network timeout" };
    throw error;
}

async function main(): Promise<void> {
    try {
        const result: string = await riskyOperation();
        console.log(result); // "result value"
    } catch (error: Error) {
        console.error(error.message); // "network timeout"
    } finally {
        console.log("cleanup complete");
    }
}
```

A `throw` inside an async function rejects its returned Promise.

```tyrus
async function validate(value: i32): Promise<i32> {
    if (value < 0) {
        throw { message: "value must be non-negative" };
    }
    return value;
}

async function main(): Promise<void> {
    try {
        const result: i32 = await validate(-1);
    } catch (error: Error) {
        console.error(error.message); // "value must be non-negative"
    }
}
```

## AggregateError

When multiple operations fail, `AggregateError` groups all rejection reasons.

```tyrus
async function main(): Promise<void> {
    try {
        await Promise.reject<i32>({
            message: "multi failure",
        });
    } catch (error: Error) {
        console.error(error.message); // "multi failure"
    }
}
```

## Promise.resolve and Promise.reject

Create resolved or rejected promises directly.

```tyrus
async function main(): Promise<void> {
    const resolved: Promise<i32> = Promise.resolve(42);
    const value: i32 = await resolved;
    console.log(value); // 42

    try {
        const rejected: Promise<i32> = Promise.reject<i32>({ message: "boom" });
        await rejected;
    } catch (error: Error) {
        console.error(error.message); // "boom"
    }
}
```

## Promise.all

Wait for all promises to resolve. Rejects immediately if any promise rejects.

```tyrus
async function loadUsers(): Promise<string[]> {
    return ["Ada", "Grace"];
}

async function loadScores(): Promise<i32[]> {
    return [95, 87];
}

async function main(): Promise<void> {
    const [users, scores] = await Promise.all<string[] | i32[]>([
        loadUsers(),
        loadScores(),
    ]);
    console.log(users);  // ["Ada", "Grace"]
    console.log(scores); // [95, 87]
}
```

## Promise.allSettled

Wait for all promises to settle (resolve or reject). Never rejects.

```tyrus
async function main(): Promise<void> {
    const results: PromiseSettledResult<i32>[] = await Promise.allSettled<i32>([
        Promise.resolve(42),
        Promise.reject<i32>({ message: "expected failure" }),
    ]);

    for (const result of results) {
        if (result.status === "fulfilled") {
            console.log(`resolved: ${result.value}`); // "resolved: 42"
        } else {
            console.log(`rejected: ${result.reason.message}`); // "rejected: expected failure"
        }
    }
}
```

## Promise.race

Resolves or rejects with the first settled promise.

```tyrus
async function fastService(): Promise<string> {
    return "fast-result";
}

async function slowService(): Promise<string> {
    return "slow-result";
}

async function main(): Promise<void> {
    const winner: string = await Promise.race<string>([
        fastService(),
        slowService(),
    ]);
    console.log(winner); // "fast-result"
}
```

## Promise.any

Resolves with the first successful promise. Rejects only if all promises reject.

```tyrus
async function primarySource(): Promise<string> {
    const error: Error = { message: "primary down" };
    throw error;
}

async function fallbackSource(): Promise<string> {
    return "fallback-result";
}

async function main(): Promise<void> {
    const result: string = await Promise.any<string>([
        primarySource(),
        fallbackSource(),
    ]);
    console.log(result); // "fallback-result"
}
```

## Promise.withResolvers

Create a promise with external resolve and reject functions.

```tyrus
function createDeferred(): Promise<string> {
    const { promise, resolve, reject } = Promise.withResolvers<string>();
    resolve("done");
    return promise;
}

async function main(): Promise<void> {
    const result: string = await createDeferred();
    console.log(result); // "done"
}
```

## then, catch, and finally

Chain promise continuations without `await`.

```tyrus
async function main(): Promise<void> {
    Promise.resolve(42)
        .then((value: i32) => {
            console.log(value); // 42
        })
        .catch((error: Error) => {
            console.error(error.message);
        })
        .finally(() => {
            console.log("settled");
        });
}
```

## Cooperative Cancellation

Use `cancel` from `tyrus:tasks` to cooperatively cancel a pending promise.

```tyrus
import { cancel, sleep } from "tyrus:tasks";

async function longRunning(): Promise<string> {
    await sleep(5000);
    return "done";
}

async function main(): Promise<void> {
    const pending: Promise<string> = longRunning();
    const wasCancelled: boolean = cancel(pending, "user abort");
    console.log(wasCancelled); // true

    try {
        const result: string = await pending;
    } catch (error: Error) {
        console.error(error.message); // "user abort"
    }
}
```

## Sleep

Delay execution without blocking the executor thread.

```tyrus
import { sleep } from "tyrus:tasks";

async function countdown(): Promise<void> {
    for (let i: i32 = 3; i > 0; i -= 1) {
        console.log(i);
        await sleep(1000);
    }
    console.log("go!");
}

async function main(): Promise<void> {
    await countdown();
}
```

## Promise Combinators in Practice

```tyrus
import { sleep } from "tyrus:tasks";

async function fetchWithTimeout(url: string, timeoutMs: i64): Promise<string> {
    const fetchOp = async (): Promise<string> => {
        // Simulated fetch
        return `data from ${url}`;
    };

    const timeoutOp = async (): Promise<string> => {
        await sleep(timeoutMs);
        throw { message: `timeout after ${timeoutMs}ms` };
    };

    return await Promise.race<string>([fetchOp(), timeoutOp()]);
}

async function main(): Promise<void> {
    const data: string = await fetchWithTimeout("api.example.com", 5000);
    console.log(data); // "data from api.example.com"
}
```

## Error Examples

::: danger Async function must return Promise
An async function that returns a non-Promise type is a compile error:

```tyrus
async function bad(): i32 { // [!code error]
    return 42;
}
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:1:23
   |
 1 | async function bad(): i32 {
   |                       ^^^ async function must return `Promise<T>`
   |
help: change the return type to `Promise<i32>`
```

:::

::: warning Discarded Promise
A Promise that is not awaited, returned, or stored produces a warning:

```tyrus
async function fetchData(): Promise<i32> {
    return 42;
}

async function main(): Promise<void> {
    fetchData(); // [!code warning]
}
```

```text
warning[async-unused-promise]: promise not consumed
  --> src/main.tyr:6:5
   |
 6 |     fetchData();
   |     ^^^^^^^^^^
   |
help: await the promise, return it, or store it for later await
```

:::

::: danger await outside async
Using `await` outside an async function is a compile error:

```tyrus
async function getData(): Promise<i32> {
    return 42;
}

function sync(): void {
    const value: i32 = await getData(); // [!code error]
}
```

```text
error[E0669]: await used outside of async function
  --> src/main.tyr:7:23
   |
 7 |     const value: i32 = await getData();
   |                       ^^^^^
   |
help: mark the enclosing function as `async`
```

:::
