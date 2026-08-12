---
title: HttpError
description: Typed HTTP error constructors from tyrus:http.
---

# HttpError

`HttpError` provides typed constructors for expected HTTP failures.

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

<SignatureBlock>const error = HttpError.custom(HttpStatus.TooManyRequests, "rate_limit", "Too many requests");</SignatureBlock>


```tyrus
import { HttpError, HttpStatus } from "tyrus:http";

return reply.error(HttpError.NotFound("User not found"));
```
