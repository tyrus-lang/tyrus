---
title: HttpError
description: Construtores tipados de erro HTTP de rsts:http.
---

# HttpError

`HttpError` fornece construtores tipados para falhas HTTP esperadas.

```rsts
import { HttpError, HttpStatus } from "rsts:http";

return reply.error(HttpError.NotFound("User not found"));
```

## Construtores

| Construtor | Assinatura |
|------------|------------|
| `BadRequest` | `(message: string) => HttpError` |
| `Unauthorized` | `(message: string) => HttpError` |
| `Forbidden` | `(message: string) => HttpError` |
| `NotFound` | `(message: string) => HttpError` |
| `Conflict` | `(message: string) => HttpError` |
| `UnprocessableEntity` | `(message: string) => HttpError` |
| `InternalServerError` | `(message: string) => HttpError` |
| `custom` | `(status: HttpStatus, errorCode: string, message: string) => HttpError` |

```rsts
const error = HttpError.custom(HttpStatus.TooManyRequests, "rate_limit", "Too many requests");
```
