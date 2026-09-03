---
title: Tipos HTTP sin procesar
description: Use los contratos sin procesar de solicitud, respuesta y CORS de tyrus:http.
---

# Tipos HTTP sin procesar

`HttpRequest`, `HttpResponse`, `CorsOptions` y `CookieOptions` son interfaces explícitas exportadas por `tyrus:http`. Impórtelas solo al trabajar en el límite HTTP sin procesar. Los controllers normalmente deben usar la solicitud inferida por el schema de la ruta y enviar mediante `HttpReply`.

`HttpRequest` expone el método de solicitud, la ruta y los canales string sin procesar `body`, `params`, `query`, `headers` y `cookies`. `HttpResponse` tiene el campo numérico `status` y los campos string `body` y `cookies`. Está destinado a un pre-handler que debe detener una solicitud antes de que se ejecute el controller.

`CorsOptions` está completo cuando está presente: `origin`, `methods`, `allowedHeaders`, `exposedHeaders`, `credentials` y `maxAge` son obligatorios. Cuando `credentials` es `true`, `origin` debe contener orígenes explícitos y no puede contener `"*"`.

`CookieOptions` tiene los campos opcionales `domain`, `path`, `maxAge`, `secure`, `httpOnly` y `sameSite`. `sameSite` acepta `"Lax"`, `"Strict"` o `"None"`; `"None"` requiere `secure: true`.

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
