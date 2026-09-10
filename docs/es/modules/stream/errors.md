---
title: StreamError
description: Inspecciona fallos recuperables de operaciones de stream.
---

# StreamError

`StreamError` es el tipo estructurado de error usado por operaciones recuperables de stream.

<SignatureBlock>interface StreamError { readonly code: string; readonly message: string }</SignatureBlock>

## Campos

| Campo | Tipo | Finalidad |
| --- | --- | --- |
| `code` | `string` | Identificador estable para manejo programático. |
| `message` | `string` | Explicación legible. |

## Uso y errores

<!-- @include: ../../../.fragments/modules/stream/errors.md -->

Usa `throws StreamError` en una función externa cuando reenvíe una operación que puede rechazar con este error.
