---
title: ExecResult
description: Inspect the result of db.exec.
---

# ExecResult

<SignatureBlock>interface ExecResult { readonly rowsAffected: u64; readonly lastInsertRowId: i64 }</SignatureBlock>

## Fields

| Field | Type | Meaning |
| --- | --- | --- |
| `rowsAffected` | `u64` | Number of rows changed by the statement. |
| `lastInsertRowId` | `i64` | SQLite last inserted row ID on the connection. For other statements, this can refer to an earlier insert. |

`import { db } from "tyrus:db"` makes the inferred `ExecResult` fields available. Import `ExecResult` separately only when naming the type in an annotation.
