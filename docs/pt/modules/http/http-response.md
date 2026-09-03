---
title: HttpResponse
description: Resposta HTTP bruta usada por pré-handlers síncronos.
---

# HttpResponse

`HttpResponse` é a resposta bruta retornada por um `preHandler` síncrono quando ele precisa interromper a requisição antes de o controller executar. Controllers normais devem usar `HttpReply`.

Ele contém `statusCode: HttpStatus`, `body: string` e `cookies: string`. O runtime valida o status HTTP final e serializa o corpo como conteúdo JSON. Defina `cookies` como string vazia quando o pré-handler não precisar enviar cookies.

Importe `HttpResponse` explicitamente junto de `HttpRequest` ao declarar um pré-handler.

```tyrus
import { HttpRequest, HttpResponse, HttpStatus } from "tyrus:http";

export function requireAuthorization(request: HttpRequest): HttpResponse | true {
    if (request.headers.includes("authorization")) {
        return true;
    }
    return { statusCode: HttpStatus.Unauthorized, body: "Authorization required", cookies: "" };
}
```
