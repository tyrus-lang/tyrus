---
title: Tareas
description: Trabajo asíncrono vinculado a owners, con estados Result tipados y cancelación.
---

# Tareas

`createTask()` modela trabajo asíncrono repetible, mientras que `Resource<T>` modela un valor cargado y conservado por el estado reactivo. Un handle de tarea expone estado reactivo, estado pendiente, el último valor correcto y datos tipados de `Result::Err`. El componente `<Task>` inicia una tarea inactiva al montarse de forma predeterminada, renderiza sus hijos y cancela la tarea cuando se descarta su owner.

## Crear una tarea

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

`createTask(work, concurrency?)` acepta trabajo con una señal de cancelación opcional y exige que la Promise devuelta se cumpla con `Result<T, E>`. Un `Err(error)` cumplido establece `status` en `"failure"` y expone el error tipado en `task.error`; una Promise rechazada establece `status` en `"failure"`, expone el rechazo en `task.exception` y lo envía al `ErrorBoundary` más cercano.

## Políticas de concurrencia

- `"latest"` es el valor predeterminado; cada ejecución cancela las anteriores cuando es posible y solo la más reciente puede actualizar el handle.
- `"parallel"` inicia todas las ejecuciones; la iniciada más recientemente controla el resultado visible, y `pending` permanece en verdadero hasta que terminen todas las ejecuciones activas.
- `"queue"` ejecuta el trabajo secuencialmente en orden FIFO; el trabajo en cola comienza cuando termina la ejecución activa.

## Ciclo de vida y estados de fallo

`task.run()` inicia el trabajo y `task.cancel()` cancela el trabajo activo cuando `AbortController` está disponible, descarta el trabajo en cola, conserva el último valor correcto y cambia el estado a `"cancelled"`. Los resultados de trabajo cancelado, reemplazado o descartado no actualizan el handle. `TaskHandle<T, E>` expone `status` (`"idle"`, `"pending"`, `"success"`, `"failure"` o `"cancelled"`), `pending`, `value` opcional, `error` tipado opcional, `exception` opcional, `run()` y `cancel()`. Define `autoRun={false}` en `<Task>` para asociar la cancelación al owner sin iniciar automáticamente la tarea.
