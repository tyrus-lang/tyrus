---
title: HttpAccessLog
description: Metadados imutáveis de requisição e resposta para hooks de resposta de tyrus:http.
---

# HttpAccessLog

`HttpAccessLog` é o evento imutável recebido por um callback `app.onResponse(...)`. Ele contém apenas metadados de roteamento e resposta. Nunca inclui string de query, cabeçalhos, cookies, credenciais ou conteúdo do corpo.

## Assinatura

```tyrus
interface HttpAccessLog {
    readonly requestId: string;
    readonly method: string;
    readonly path: string;
    readonly status: HttpStatus;
    readonly duration: Duration;
}
```

`requestId` também é enviado ao cliente no cabeçalho de resposta `x-request-id`. `duration` é o tempo decorrido no servidor até o corpo da resposta terminar ou ser descartado, representado como um `Duration` de `tyrus:temporal`.

```tyrus
import { HttpAccessLog, HttpStatus } from "tyrus:http";
import { Duration } from "tyrus:temporal";

function recordAccess(access: HttpAccessLog): void {
    const duration: Duration = access.duration;
    console.error(access.requestId, access.status);
}
```
