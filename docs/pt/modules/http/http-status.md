---
title: HttpStatus
description: Códigos HTTP nomeados de tyrus:http.
---

# HttpStatus

`HttpStatus` é um enum nativo de códigos comuns de resposta HTTP.

```tyrus
import { HttpStatus } from "tyrus:http";

const status: HttpStatus = HttpStatus.Ok;
const code: i32 = HttpStatus.Created as i32;
```

## Membros

| Membro | Código |
|--------|--------|
| `Ok` | `200` |
| `Created` | `201` |
| `Accepted` | `202` |
| `NoContent` | `204` |
| `BadRequest` | `400` |
| `Unauthorized` | `401` |
| `Forbidden` | `403` |
| `NotFound` | `404` |
| `Conflict` | `409` |
| `UnprocessableEntity` | `422` |
| `TooManyRequests` | `429` |
| `InternalServerError` | `500` |

::: tip Prefira status nomeados
A regra de lint `http-no-raw-status-code` avisa quando replies usam códigos numéricos crus.
:::
