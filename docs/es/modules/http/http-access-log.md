---
title: HttpAccessLog
description: Metadatos inmutables de solicitud y respuesta para hooks de respuesta de tyrus:http.
---

# HttpAccessLog

`HttpAccessLog` es el evento inmutable recibido por un callback `app.onResponse(...)`. Contiene solo metadatos de enrutamiento y respuesta. Nunca incluye query string, cabeceras, cookies, credenciales ni contenido del cuerpo.

## Firma

```tyrus
interface HttpAccessLog {
    readonly requestId: string;
    readonly method: string;
    readonly path: string;
    readonly status: HttpStatus;
    readonly duration: Duration;
}
```

`requestId` también se envía al cliente en la cabecera de respuesta `x-request-id`. `duration` es el tiempo transcurrido en el servidor hasta que el cuerpo de respuesta termina o se descarta, representado como un `Duration` de `tyrus:temporal`.

```tyrus
import { HttpAccessLog, HttpStatus } from "tyrus:http";
import { Duration } from "tyrus:temporal";

function recordAccess(access: HttpAccessLog): void {
    const duration: Duration = access.duration;
    console.error(access.requestId, access.status);
}
```
