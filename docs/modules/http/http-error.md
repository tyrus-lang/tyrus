---
title: HttpError
description: Typed HTTP error constructors from rsts:http.
---

# HttpError

`HttpError` provides typed constructors for expected HTTP failures.

```rsts
import { HttpError, HttpStatus } from "rsts:http";

return reply.error(HttpError.NotFound("User not found"));
```

## Constructors

| Constructor | Signature |
|-------------|-----------|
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
