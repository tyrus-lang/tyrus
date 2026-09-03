---
title: Raw HTTP Types
description: Use raw tyrus:http request, response, and CORS contracts.
---

# Raw HTTP Types

`HttpRequest`, `HttpResponse`, `CorsOptions`, and `CookieOptions` are explicit interfaces exported by `tyrus:http`. Import them only when working at the raw HTTP boundary. Controllers should normally use the request inferred from a route schema and send through `HttpReply`.

`HttpRequest` exposes the request method, path, and raw string channels `body`, `params`, `query`, `headers`, and `cookies`. `HttpResponse` has `status`, `body`, and `cookies` string fields. It is intended for a pre-handler that must stop a request before the controller runs.

`CorsOptions` is complete when present: `origin`, `methods`, `allowedHeaders`, `exposedHeaders`, `credentials`, and `maxAge` are all required. When `credentials` is `true`, `origin` must contain explicit origins and cannot contain `"*"`.

`CookieOptions` has optional `domain`, `path`, `maxAge`, `secure`, `httpOnly`, and `sameSite` fields. `sameSite` accepts `"Lax"`, `"Strict"`, or `"None"`; `"None"` requires `secure: true`.

```tyrus
import { CorsOptions, createRouter, HttpReply, HttpRequest, HttpResponse, HttpRouter, HttpStatus } from "tyrus:http";

interface HealthResponse {
    ok: boolean;
}

function requireAuthorization(request: HttpRequest): HttpResponse | true {
    if (request.headers.includes("authorization")) {
        return true;
    }
    return { status: 401, body: "Authorization required", cookies: "" };
}

const cors: CorsOptions = {
    origin: ["https://example.com"],
    methods: ["GET"],
    allowedHeaders: ["Authorization"],
    exposedHeaders: [],
    credentials: false,
    maxAge: 3600,
};

const app: HttpRouter = createRouter();
app.cors(cors);
app.get("/health", {
    response: { 200: HealthResponse },
    preHandler: [requireAuthorization],
    handler: (request, reply: HttpReply<HealthResponse>) => {
        reply.status(HttpStatus.Ok).send({ ok: true });
    },
});

app.listen(3333);
```
