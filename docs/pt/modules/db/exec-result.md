---
title: ExecResult
description: Inspecione o resultado de uma mutação no banco de dados.
---

# ExecResult

<SignatureBlock>interface ExecResult { readonly rowsAffected: u64; readonly lastInsertRowId: i64 }</SignatureBlock>

## Campos

| Campo | Tipo | Significado |
| --- | --- | --- |
| `rowsAffected` | `u64` | Quantidade de linhas alteradas pelo comando. |
| `lastInsertRowId` | `i64` | O SQLite informa o ID da última inserção na conexão, que pode se referir a uma inserção anterior após outro comando. O MySQL informa o ID retornado por um comando de inserção. `Model.insertOne` no PostgreSQL retorna o `@id` inteiro gerado usando `RETURNING`; `Model.insertMany` e mutações diretas com `db.query` retornam `0` porque não solicitam um único ID gerado. |

`import { db } from "tyrus:db"` disponibiliza os campos inferidos de `ExecResult` nas mutações feitas por `db.query`. Importe `ExecResult` separadamente apenas ao citar o tipo em uma anotação.
