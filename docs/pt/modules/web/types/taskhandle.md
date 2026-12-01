---
title: Tipo TaskHandle
description: Estado reativo e controles para trabalho assíncrono ligado ao owner.
---

# TaskHandle

`TaskHandle<T, E>` é retornado por [`createTask()`](../tasks.md). Seu estado é reativo, e os tipos do valor e do erro são inferidos de `Promise<Result<T, E>>` retornada pela função de trabalho.

| Membro | Tipo | Descrição |
|--------|------|-----------|
| `status` | `string` | Estado atual: `"idle"`, `"pending"`, `"success"`, `"failure"` ou `"cancelled"`. |
| `pending` | `boolean` | Indica se ainda há trabalho ativo ou enfileirado. |
| `value` | `T?` | Último valor bem-sucedido, preservado durante novas execuções e após falha ou cancelamento. |
| `error` | `E?` | Erro tipado do último resultado `Err` cumprido. |
| `exception` | `unknown?` | Valor da rejeição quando a Promise rejeita em vez de ser cumprida com `Result`. |
| `run` | `() => void` | Inicia outra execução conforme a política de concorrência configurada. |
| `cancel` | `() => void` | Cancela trabalho ativo e remove o trabalho enfileirado. |

```tyr
import { TaskHandle, WebError, createTask, fetchText } from "tyrus:web";

const loadText = (signal: unknown): Promise<Result<string, WebError>> => {
    return fetchText("/message.txt", signal);
};

const messageTask: TaskHandle<string, WebError> = createTask(loadText);
messageTask.run();
```
