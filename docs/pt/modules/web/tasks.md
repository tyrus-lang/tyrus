---
title: Tarefas
description: Trabalho assíncrono ligado a owners, com estados Result tipados e cancelamento.
---

# Tarefas

`createTask()` modela trabalho assíncrono repetível, enquanto `Resource<T>` modela um valor carregado e mantido pelo estado reativo. Um handle de tarefa expõe status reativo, estado pendente, o último valor bem-sucedido e dados tipados de `Result::Err`. O componente `<Task>` inicia uma tarefa ociosa ao ser montado por padrão, renderiza seus filhos e cancela a tarefa quando seu owner é descartado.

## Criar uma tarefa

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

`createTask(work, concurrency?)` aceita trabalho com um sinal de cancelamento opcional e exige que a Promise retornada seja cumprida com `Result<T, E>`. Um `Err(error)` cumprido define `status` como `"failure"` e expõe o erro tipado em `task.error`; uma Promise rejeitada define `status` como `"failure"`, expõe a rejeição em `task.exception` e a envia ao `ErrorBoundary` mais próximo.

## Políticas de concorrência

- `"latest"` é o padrão; cada execução cancela as anteriores quando possível, e somente a execução mais recente pode atualizar o handle.
- `"parallel"` inicia todas as execuções; a execução iniciada mais recentemente controla o resultado visível, e `pending` permanece verdadeiro até todas as execuções ativas terminarem.
- `"queue"` executa o trabalho sequencialmente em ordem FIFO; o trabalho enfileirado começa quando a execução ativa termina.

## Ciclo de vida e falhas

`task.run()` inicia o trabalho e `task.cancel()` cancela o trabalho ativo quando `AbortController` está disponível, descarta o trabalho enfileirado, preserva o último valor bem-sucedido e muda o status para `"cancelled"`. Resultados de trabalho cancelado, substituído ou descartado não atualizam o handle. `TaskHandle<T, E>` expõe `status` (`"idle"`, `"pending"`, `"success"`, `"failure"` ou `"cancelled"`), `pending`, `value` opcional, `error` tipado opcional, `exception` opcional, `run()` e `cancel()`. Defina `autoRun={false}` em `<Task>` para associar o cancelamento ao owner sem iniciar a tarefa automaticamente.
