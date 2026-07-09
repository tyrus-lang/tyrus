---
title: createRouter
description: Create an HTTP router through rsts:http.
---

# createRouter

`createRouter` creates a native HTTP router.

```rsts
import { createRouter, HttpReply, HttpStatus } from "rsts:http";

const app: HttpRouter = createRouter();

app.get("/health", (reply: HttpReply<{ ok: boolean }>): void => {
    reply.status(HttpStatus.Ok).send({ ok: true });
});
```

## Signature

```typescript
createRouter(): HttpRouter
```
