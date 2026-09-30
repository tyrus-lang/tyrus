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
| `lastInsertRowId` | `i64` | O SQLite informa o ID da última inserção na conexão, que pode se referir a uma inserção anterior após outro comando. O MySQL informa o ID retornado por um comando de inserção. O PostgreSQL informa `0` porque esse contrato de retorno não tem um valor equivalente nesse backend. |

`import { db } from "tyrus:db"` disponibiliza os campos inferidos de `ExecResult` nas mutações feitas por `db.query`. Importe `ExecResult` separadamente apenas ao citar o tipo em uma anotação.
