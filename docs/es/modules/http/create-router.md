---
title: createRouter
description: Crea un router HTTP mediante rsts:http.
---

# createRouter

`createRouter` crea un router HTTP nativo.

```rsts
import { createRouter, HttpReply, HttpStatus } from "rsts:http";

const app: HttpRouter = createRouter();

app.get("/health", (reply: HttpReply<{ ok: boolean }>): void => {
    reply.status(HttpStatus.Ok).send({ ok: true });
});
```

## Firma

```typescript
createRouter(): HttpRouter
```
