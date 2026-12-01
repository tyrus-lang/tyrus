---
title: Type TaskHandle
description: Reactive state and controls for owner-scoped asynchronous work.
---

# TaskHandle

`TaskHandle<T, E>` is returned by [`createTask()`](../tasks.md). Its state is reactive, and the value and error types are inferred from the work function's `Promise<Result<T, E>>`.

| Member | Type | Description |
|--------|------|-------------|
| `status` | `string` | Current state: `"idle"`, `"pending"`, `"success"`, `"failure"`, or `"cancelled"`. |
| `pending` | `boolean` | Whether active or queued work remains. |
| `value` | `T?` | The last successful value, retained during later work and after failure or cancellation. |
| `error` | `E?` | The typed error from the latest fulfilled `Err` result. |
| `exception` | `unknown?` | The rejection value when the work Promise rejects instead of fulfilling with `Result`. |
| `run` | `() => void` | Starts another run using the configured concurrency policy. |
| `cancel` | `() => void` | Cancels active work and removes queued work. |

```tyr
import { TaskHandle, WebError, createTask, fetchText } from "tyrus:web";

const loadText = (signal: unknown): Promise<Result<string, WebError>> => {
    return fetchText("/message.txt", signal);
};

const messageTask: TaskHandle<string, WebError> = createTask(loadText);
messageTask.run();
```
