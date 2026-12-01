---
title: Tasks
description: Owner-scoped asynchronous work with typed Result states and cancellation.
---

# Tasks

`createTask()` models repeatable asynchronous work, while `Resource<T>` models a value loaded and retained by reactive state. A task handle exposes reactive status, pending state, the last successful value, and typed `Result::Err` data. The `<Task>` component starts an idle task when mounted by default, renders its children, and cancels the task when its owner is disposed.

## Create a task

```tyr
import { Match, Switch, Task, WebError, createTask, fetchJson } from "tyrus:web";

interface Account {
    name: string;
}

const accountTask = createTask((signal: unknown): Promise<Result<Account, WebError>> => {
    return fetchJson<Account>("/api/account", signal);
}, "latest");

export const AccountPanel = () => (
    <Task task={accountTask}>
        <Switch fallback={<p>Waiting to start.</p>}>
            <Match when={accountTask.status === "pending"}><p>Loading account.</p></Match>
            <Match when={accountTask.status === "success"}><p>{accountTask.value?.name}</p></Match>
            <Match when={accountTask.status === "failure"}><p>{accountTask.error?.message ?? "The task failed."}</p></Match>
            <Match when={accountTask.status === "cancelled"}><p>Loading was cancelled.</p></Match>
        </Switch>
    </Task>
);
```

`createTask(work, concurrency?)` accepts work with an optional abort signal and requires the returned Promise to fulfill with `Result<T, E>`. A fulfilled `Err(error)` sets `status` to `"failure"` and exposes the typed error through `task.error`; a rejected Promise sets `status` to `"failure"`, exposes the rejection through `task.exception`, and is sent to the nearest `ErrorBoundary`.

## Concurrency policies

- `"latest"` is the default; each run aborts earlier runs when possible and only the newest run may update the handle.
- `"parallel"` starts every run; the most recently started run owns the visible result, and `pending` remains true until all active runs settle.
- `"queue"` runs work sequentially in FIFO order; queued work starts after the active run settles.

## Lifecycle and failure states

`task.run()` starts work and `task.cancel()` aborts active work when `AbortController` is available, discards queued work, preserves the last successful value, and changes the status to `"cancelled"`. Results from canceled, superseded, or disposed work cannot update the handle. `TaskHandle<T, E>` exposes `status` (`"idle"`, `"pending"`, `"success"`, `"failure"`, or `"cancelled"`), `pending`, optional `value`, optional typed `error`, optional `exception`, `run()`, and `cancel()`. Set `autoRun={false}` on `<Task>` to attach owner-scoped cancellation without starting the task automatically.
