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
| `lastInsertRowId` | `i64` | ID da última inserção na conexão SQLite. Em outros comandos, pode referir-se a uma inserção anterior. |

`import { db } from "tyrus:db"` disponibiliza os campos inferidos de `ExecResult` nas mutações feitas por `db.query`. Importe `ExecResult` separadamente apenas ao citar o tipo em uma anotação.
