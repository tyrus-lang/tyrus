---
title: Tipo TaskHandle
description: Estado reactivo y controles para trabajo asíncrono vinculado al owner.
---

# TaskHandle

`TaskHandle<T, E>` lo devuelve [`createTask()`](../tasks.md). Su estado es reactivo, y los tipos del valor y el error se infieren de `Promise<Result<T, E>>` devuelta por la función de trabajo.

| Miembro | Tipo | Descripción |
|---------|------|-------------|
| `status` | `string` | Estado actual: `"idle"`, `"pending"`, `"success"`, `"failure"` o `"cancelled"`. |
| `pending` | `boolean` | Indica si queda trabajo activo o en cola. |
| `value` | `T?` | Último valor correcto, conservado durante trabajos posteriores y después de un fallo o cancelación. |
| `error` | `E?` | Error tipado del último resultado `Err` cumplido. |
| `exception` | `unknown?` | Valor del rechazo cuando la Promise se rechaza en vez de cumplirse con `Result`. |
| `run` | `() => void` | Inicia otra ejecución según la política de concurrencia configurada. |
| `cancel` | `() => void` | Cancela el trabajo activo y elimina el trabajo en cola. |

```tyr
import { TaskHandle, WebError, createTask, fetchText } from "tyrus:web";

const loadText = (signal: unknown): Promise<Result<string, WebError>> => {
    return fetchText("/message.txt", signal);
};

const messageTask: TaskHandle<string, WebError> = createTask(loadText);
messageTask.run();
```
