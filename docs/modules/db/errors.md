---
title: DbError
description: Inspect recoverable errors from tyrus:db operations.
---

# DbError

`DbError` is the structured error type for recoverable database failures.

<SignatureBlock>interface DbError { readonly code: string; readonly message: string }</SignatureBlock>

## Fields

| Field | Type | Purpose |
| --- | --- | --- |
| `code` | `string` | Stable identifier for programmatic handling, such as `ERR_DB_QUERY_FAILED`. |
| `message` | `string` | Human-readable explanation of the failure. |

Database operations return `Result<T, DbError>`. Handle failures with `onfail`, `?`, or pattern matching. The `tyrus:db` API does not use `throws`.
