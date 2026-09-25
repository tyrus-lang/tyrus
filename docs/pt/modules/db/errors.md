---
title: DbError
description: Consulte erros recuperáveis das operações de tyrus:db.
---

# DbError

`DbError` é o tipo estruturado de erro para falhas recuperáveis de banco de dados.

<SignatureBlock>interface DbError { readonly code: string; readonly message: string }</SignatureBlock>

## Campos

| Campo | Tipo | Finalidade |
| --- | --- | --- |
| `code` | `string` | Identificador estável para tratamento programático, como `ERR_DB_QUERY_FAILED`. |
| `message` | `string` | Explicação legível da falha. |

Operações de banco retornam `Result<T, DbError>`. Trate falhas com `onfail`, `?` ou pattern matching. A API `tyrus:db` não usa `throws`.
