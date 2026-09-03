---
title: HttpResponse
description: Raw HTTP response used by synchronous pre-handlers.
---

# HttpResponse

`HttpResponse` is the raw response returned by a synchronous `preHandler` when it must stop the request before the controller runs. Normal controllers should use `HttpReply` instead.

It contains `statusCode: HttpStatus`, `body: string`, and `cookies: string`. The runtime validates the final HTTP status and serializes the body as JSON content. Set `cookies` to an empty string when the pre-handler does not need to emit cookies.

Import `HttpResponse` explicitly together with `HttpRequest` when declaring a pre-handler.

```tyrus
import { HttpRequest, HttpResponse, HttpStatus } from "tyrus:http";

export function requireAuthorization(request: HttpRequest): HttpResponse | true {
    if (request.headers.includes("authorization")) {
        return true;
    }
    return { statusCode: HttpStatus.Unauthorized, body: "Authorization required", cookies: "" };
}
```
