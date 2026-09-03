---
title: Tipos HTTP brutos
description: Use os contratos brutos de requisição, resposta e CORS de tyrus:http.
---

# Tipos HTTP brutos

`HttpRequest`, `HttpResponse`, `CorsOptions` e `CookieOptions` são interfaces explícitas exportadas por `tyrus:http`. Importe-as somente ao trabalhar na fronteira HTTP bruta. Controllers normalmente devem usar a requisição inferida pelo schema da rota e enviar por `HttpReply`.

`HttpRequest` expõe o método, o caminho e os canais string brutos `body`, `params`, `query`, `headers` e `cookies`. `HttpResponse` possui o campo numérico `status` e os campos string `body` e `cookies`. Ele é destinado a um pré-handler que precisa interromper uma requisição antes de o controller executar.

`CorsOptions` é completo quando presente: `origin`, `methods`, `allowedHeaders`, `exposedHeaders`, `credentials` e `maxAge` são todos obrigatórios. Quando `credentials` é `true`, `origin` deve conter origens explícitas e não pode conter `"*"`.

`CookieOptions` possui os campos opcionais `domain`, `path`, `maxAge`, `secure`, `httpOnly` e `sameSite`. `sameSite` aceita `"Lax"`, `"Strict"` ou `"None"`; `"None"` exige `secure: true`.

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
