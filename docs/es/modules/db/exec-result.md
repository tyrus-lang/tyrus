---
title: ExecResult
description: Inspecciona el resultado de una mutación en la base de datos.
---

# ExecResult

<SignatureBlock>interface ExecResult { readonly rowsAffected: u64; readonly lastInsertRowId: i64 }</SignatureBlock>

## Campos

| Campo | Tipo | Significado |
| --- | --- | --- |
| `rowsAffected` | `u64` | Número de filas cambiadas por el comando. |
| `lastInsertRowId` | `i64` | ID de la última inserción en la conexión SQLite. Para otros comandos, puede referirse a una inserción anterior. |

`import { db } from "tyrus:db"` permite acceder a los campos inferidos de `ExecResult` en las mutaciones realizadas con `db.query`. Importa `ExecResult` por separado solo si nombras el tipo en una anotación.
