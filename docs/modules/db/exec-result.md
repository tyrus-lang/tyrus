---
title: ExecResult
description: Inspect the result of a database mutation.
---

# ExecResult

<SignatureBlock>interface ExecResult { readonly rowsAffected: u64; readonly lastInsertRowId: i64 }</SignatureBlock>

## Fields

| Field | Type | Meaning |
| --- | --- | --- |
| `rowsAffected` | `u64` | Number of rows changed by the statement. |
| `lastInsertRowId` | `i64` | SQLite reports the connection last inserted row ID, which can refer to an earlier insert after another statement. MySQL reports the ID returned by an insert statement. PostgreSQL reports `0` because it has no equivalent value in this result contract. |

`import { db } from "tyrus:db"` makes the inferred `ExecResult` fields available for mutation calls to `db.query`. Import `ExecResult` separately only when naming the type in an annotation.
