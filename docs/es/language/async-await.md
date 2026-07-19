---
title: Async y Await
description: Funciones async, expresiones await, Promise<T>, combinadores y cancelación cooperativa en tyrus.
---

# Async y Await

tyrus admite funciones `async` ejecutables, expresiones `await`, valores nativos `Promise<T>` y manejo estructurado de rechazos.

## Funciones Async

Declara una función async con la palabra clave `async`. Retorna un `Promise<T>` que se resuelve al tipo interno.

```tyrus
async function fetchUser(): Promise<string> {
    return "Ada";
}

async function main(): Promise<void> {
    const name: string = await fetchUser();
    console.log(name); // "Ada"
}
```

Una función async con retorno `void` retorna `Promise<void>` y no porta un payload.

```tyrus
async function logMessage(message: string): Promise<void> {
    console.log(message); // "hello from tyrus"
}

async function main(): Promise<void> {
    await logMessage("hello from tyrus");
}
```

## Await de nivel superior

Una `async function main(): Promise<void>` sin parámetros puede suspenderse en múltiples declaraciones `await` de nivel superior.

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

## Funciones flecha async

Las funciones flecha async siguen la misma sintaxis.

```tyrus
const fetchData = async (): Promise<i32> => {
    return 42;
};

async function main(): Promise<void> {
    const value: i32 = await fetchData();
    console.log(value); // 42
}
```

## Manejo de errores

Usa `try`/`catch`/`finally` para manejar rechazos async.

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

Un `throw` dentro de una función async rechaza el Promise que retorna.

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

Cuando múltiples operaciones fallan, `AggregateError` agrupa todas las razones de rechazo.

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

## Promise.resolve y Promise.reject

Crea promises resueltos o rechazados directamente.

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

Espera a que todos los promises se resuelvan. Rechaza inmediatamente si algún promise se rechaza.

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

Espera a que todos los promises se resuelvan o rechacen. Nunca rechaza.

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

Resuelve o rechaza con el primer promise que se resuelva.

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

Resuelve con el primer promise exitoso. Rechaza solo si todos los promises se rechazan.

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

Crea un promise con funciones externas de resolve y reject.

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

## then, catch y finally

Encadena continuaciones de promise sin `await`.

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

## Cancelación cooperativa

Usa `cancel` de `tyrus:tasks` para cancelar cooperativamente un promise pendiente.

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

Retrasa la ejecución sin bloquear el hilo executor.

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

## Combinadores de Promise en la práctica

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

## Ejemplos de Error

::: danger La función async debe retornar Promise
Una función async que retorna un tipo que no es Promise es un error de compilación:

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

::: warning Promise descartado
Un Promise que no se espera, retorna ni almacena produce una advertencia:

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

::: danger await fuera de async
Usar `await` fuera de una función async es un error de compilación:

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
