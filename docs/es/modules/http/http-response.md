---
title: HttpResponse
description: Response HTTP sin procesar usada por pre-handlers síncronos.
---

# HttpResponse

`HttpResponse` es la response sin procesar devuelta por un `preHandler` síncrono cuando debe detener la solicitud antes de que se ejecute el controller. Los controllers normales deben usar `HttpReply`.

Contiene `statusCode: HttpStatus`, `body: string` y `cookies: string`. El runtime valida el status HTTP final y serializa el cuerpo como contenido JSON. Defina `cookies` como string vacía cuando el pre-handler no necesite enviar cookies.

Importe `HttpResponse` explícitamente junto con `HttpRequest` al declarar un pre-handler.

```tyrus
import { HttpRequest, HttpResponse, HttpStatus } from "tyrus:http";

export function requireAuthorization(request: HttpRequest): HttpResponse | true {
    if (request.headers.includes("authorization")) {
        return true;
    }
    return { statusCode: HttpStatus.Unauthorized, body: "Authorization required", cookies: "" };
}
```
