---
title: Transactions
description: Explicit SQL transaction handles for grouping db.query operations.
---

# Database transactions

Use `db.beginTransaction()` to start a transaction, pass its handle as `{ transaction }` in the third argument to `db.query`, then finish with `db.commitTransaction(transaction)` or `db.rollbackTransaction(transaction)`. Each call is asynchronous and returns `Promise<Result<T, DbError>>`; handle every result with `onfail`, `?`, or pattern matching.

`db.beginTransaction()` returns `Promise<Result<DbTransaction, DbError>>`; commit and rollback return `Promise<Result<void, DbError>>`. Import `DbTransaction` from `tyrus:db` only when writing it in an explicit type annotation; inferred handles do not need a separate import.

## Scope

The transaction handle pins SQL queries to one connection and transaction for SQLite, PostgreSQL, or MySQL. The current public transaction context applies to `db.query`; Model methods do not accept it yet. MongoDB transactions are not available through this API.

Transactions are explicit: a successful sequence must commit, while a failed sequence should roll back before returning the error. If a transaction is abandoned without either operation, the runtime rolls it back when the database service shuts down; do not use this as normal control flow.

The handle is opaque and must be passed back unchanged. It is not a row ID or a security token, and applications should not expose it to clients.
