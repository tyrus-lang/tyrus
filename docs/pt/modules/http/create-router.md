---
title: createRouter
description: Crie um router HTTP por rsts:http.
---

# createRouter

`createRouter` cria um router HTTP nativo.

```rsts
import { createRouter, HttpReply, HttpStatus } from "rsts:http";

const app: HttpRouter = createRouter();

app.get("/health", (reply: HttpReply<{ ok: boolean }>): void => {
    reply.status(HttpStatus.Ok).send({ ok: true });
});
```

## Assinatura

```typescript
createRouter(): HttpRouter
```
