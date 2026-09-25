---
title: DbError
description: Consulta errores recuperables de las operaciones de tyrus:db.
---

# DbError

`DbError` es el tipo estructurado de error para fallos recuperables de base de datos.

<SignatureBlock>interface DbError { readonly code: string; readonly message: string }</SignatureBlock>

## Campos

| Campo | Tipo | Finalidad |
| --- | --- | --- |
| `code` | `string` | Identificador estable para el tratamiento programático, como `ERR_DB_QUERY_FAILED`. |
| `message` | `string` | Explicación legible del fallo. |

Las operaciones de base devuelven `Result<T, DbError>`. Trata los fallos con `onfail`, `?` o pattern matching. La API `tyrus:db` no usa `throws`.
