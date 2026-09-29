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

Database operations return `Promise<Result<T, DbError>>`. Await each call to receive the `Result`, then handle failures with `onfail`, `?`, or pattern matching. The `tyrus:db` API does not use `throws`.

## Runtime codes

| Code | Meaning |
| --- | --- |
| `ERR_DB_CONNECTION_FAILED` | The configured SQLite database could not be opened. |
| `ERR_DB_SQLITE_BUSY` | SQLite could not acquire the required lock before the timeout. |
| `ERR_DB_SQLITE_CONSTRAINT` | A database constraint rejected the change. |
| `ERR_DB_EXECUTE_FAILED` | SQLite rejected or could not execute the statement. |
| `ERR_DB_INVALID_PARAMETERS` | Parameters could not be encoded as supported database values. |
| `ERR_DB_VALUE_OUT_OF_RANGE` | A value could not be represented by the target SQLite type. |
