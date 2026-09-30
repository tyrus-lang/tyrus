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
| `ERR_DB_CONNECTION_FAILED` | The configured database backend could not be connected. |
| `ERR_DB_CONNECTION_CONFIGURATION` | The environment variable named by `database.connectionEnv` is missing. |
| `ERR_DB_INVALID_CONFIGURATION` | The runtime database target is malformed or does not match a supported configuration. |
| `ERR_DB_INVALID_CONNECTION` | The connection variable does not contain a valid URL for the configured backend. The URL is never included in the error message. |
| `ERR_DB_BACKEND_UNAVAILABLE` | The configured backend does not have a runtime driver in this build. |
| `ERR_DB_INVALID_SQL` | SQL could not be prepared for the configured backend. |
| `ERR_DB_FEATURE_UNSUPPORTED` | The configured backend does not support the requested database feature. |
| `ERR_DB_SQLITE_BUSY` | SQLite could not acquire the required lock before the timeout. |
| `ERR_DB_SQLITE_CONSTRAINT` | A database constraint rejected the change. |
| `ERR_DB_EXECUTE_FAILED` | The configured database backend rejected or could not execute the statement. |
| `ERR_DB_INVALID_PARAMETERS` | Parameters could not be encoded as supported database values. |
| `ERR_DB_VALUE_OUT_OF_RANGE` | A value could not be represented by the target database type. |
