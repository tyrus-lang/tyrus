---
title: rsts:http
description: APIs HTTP nativas para services rsts y proyectos API generados.
---

# rsts:http

`rsts:http` es la superficie HTTP nativa para servidor y rutas. Está pensado para proyectos API generados con `rsts new --target api` y para services explícitos que necesitan helpers tipados de request y response.

## Imports

```typescript
import { HttpStatus, serve } from "rsts:http";
```

## Status codes

Prefiere miembros de `HttpStatus` en lugar de códigos numéricos crudos. La regla de lint `http-no-raw-status-code` avisa cuando una respuesta usa un entero directamente.

```typescript
import { HttpStatus } from "rsts:http";

export function health(reply: HttpReply): void {
    reply.status(HttpStatus.Ok).send({ ok: true });
}
```

## Replies

Los controllers deben completar todo camino exitoso con la API oficial de reply.

```typescript
export function createUserController(reply: HttpReply): void {
    reply.status(HttpStatus.Created).send({ id: 1 });
}
```

`controller-must-send-response` valida esto en tiempo de lint para proyectos con target API.

## Capas de API

Los proyectos API generados siguen capas route, controller, service y repository. Los archivos de route declaran ruteo HTTP, los controllers traducen fronteras HTTP, los services contienen comportamiento de negocio y los repositories concentran acceso directo a la base de datos.

```typescript
// routes/users.rsts
router.post("/users", createUserController);

// controllers/users.rsts
export function createUserController(reply: HttpReply): void {
    reply.status(HttpStatus.Created).send({ ok: true });
}
```

Las reglas de lint de API mantienen las capas separadas: los controllers no deben acceder a la base de datos directamente, los services no deben depender de `HttpReply` y los repositories no deben lanzar errores de la capa HTTP.

## Errores

Las fallas de runtime y validación deben pasar por helpers de runtime y escribir diagnósticos en stderr. Los cuerpos normales de respuesta siguen siendo parte de la respuesta HTTP, no de stdout del terminal.
