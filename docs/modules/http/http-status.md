---
title: HttpStatus
description: Named HTTP status codes from tyrus:http.
---

# HttpStatus

`HttpStatus` is a native enum of common HTTP response status codes.

```tyrus
import { HttpStatus } from "tyrus:http";

const status: HttpStatus = HttpStatus.Ok;
const code: i32 = HttpStatus.Created as i32;
```

## Members

| Member | Code |
|--------|------|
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

::: tip Prefer named status values
The `http-no-raw-status-code` lint rule warns when replies use raw numeric status codes.
:::
