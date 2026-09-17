---
title: createRouter
description: Crea un router HTTP mediante tyrus:http.
---

# createRouter

`createRouter` crea un router HTTP nativo. Las rutas se declaran con un objeto de ruta: `response` mapea cada status code a la interface que describe su payload, y `handler` recibe `(request, reply)`. Todo status que un handler envía debe estar declarado en `response`, así que `reply.status(...).send(...)` se valida contra el schema.

<SignatureBlock>createRouter(): HttpRouter</SignatureBlock>



<!-- @include: ../../../.fragments/modules/http/create-router/createrouter.md -->
## Patrones de ruta

El router soporta métodos HTTP estándar y parámetros de ruta:

<!-- @include: ../../../.fragments/modules/http/create-router/route-patterns.md -->

## Manejo de errores

Usa constructores `HttpError` para retornar respuestas de error tipadas:

<!-- @include: ../../../.fragments/modules/http/create-router/error-handling.md -->
