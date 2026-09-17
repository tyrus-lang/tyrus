---
title: HttpStatus
description: Códigos HTTP nombrados de tyrus:http.
---

# HttpStatus

`HttpStatus` es un enum nativo de códigos comunes de respuesta HTTP.

<!-- @include: ../../../.fragments/modules/http/http-status/httpstatus.md -->

## Miembros

| Miembro | Código |
|---------|--------|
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

::: tip Prefiere status nombrados
La regla de lint `http-no-raw-status-code` avisa cuando replies usan códigos numéricos crudos.
:::
