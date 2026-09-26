---
title: ExecResult
description: Inspecciona el resultado de db.exec.
---

# ExecResult

<SignatureBlock>interface ExecResult { readonly rowsAffected: u64; readonly lastInsertRowId: i64 }</SignatureBlock>

## Campos

| Campo | Tipo | Significado |
| --- | --- | --- |
| `rowsAffected` | `u64` | Número de filas cambiadas por el comando. |
| `lastInsertRowId` | `i64` | ID de la última inserción en la conexión SQLite. Para otros comandos, puede referirse a una inserción anterior. |

Importa `ExecResult` explícitamente para acceder a sus campos, incluso cuando su tipo se infiere de `db.exec`.
