---
title: Database
description: SQLite schema snapshots and the tyrus:db API.
---

# tyrus:db

`tyrus:db` provides SQLite statements with offline schema validation. Configure `database` in `tyrus.json`, create the database schema, and run `tyrus db introspect` before building. See [Database schema commands](/tooling/cli#database-schema-commands).

## Available API

- [`db.exec`](./exec.md) executes a parameterized `INSERT`, `UPDATE`, or `DELETE` and returns `Result<ExecResult, DbError>`.
- [`db.getOne<T>`](./get-one.md) executes a validated `SELECT` and returns `Result<DbOne<T>, DbError>`.
- [`db.getMany<T>`](./get-many.md) executes a validated `SELECT` and decodes every row into the requested interface, returning `Result<T[], DbError>`.
- [`DbOne<T>`](./db-one.md) wraps one optional row in its `value` field.
- [`ExecResult`](./exec-result.md) reports affected rows and the last inserted row ID.
- [`DbError`](./errors.md) contains a stable error code and readable message.
- [SQL safety](./security.md) describes parameter binding, literal-only SQL, and the supported query subset.

Builds and the Language Server validate against the local snapshot without opening a database connection. Runtime calls use the configured SQLite database. Recoverable failures use `Result`, never `throws`.
