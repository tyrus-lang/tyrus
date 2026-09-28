---
title: Database
description: SQLite schema snapshots and the tyrus:db API.
---

# tyrus:db

`tyrus:db` provides SQLite statements with offline schema validation. Configure `database` in `tyrus.json`, create the database schema, and run `tyrus db introspect` before building. See [Database schema commands](/tooling/cli#database-schema-commands).

## Available API

- [`db.query<T>`](./query.md) executes a validated `SELECT` and returns `Result<T[], DbError>`; SQL mutations use the same function and return `Result<ExecResult, DbError>`.
- [`db.findMany<T>`](./find-many.md) queries model records with typed, parameterized filters.
- [Database models](./models.md) declare and validate explicit SQLite table and column mappings.
- [SQL joins](./joins.md) describe inner and outer joins and the optional result fields they require.
- [`COUNT`, `SUM`, `AVG`, `MIN`, `MAX`](./aggregates.md) describe aggregate projections, result types, and empty-result behavior.
- [`DbOne<T>`](./db-one.md) is the optional-row wrapper reserved for ORM single-result operations.
- [`ExecResult`](./exec-result.md) reports affected rows and the last inserted row ID.
- [`DbError`](./errors.md) contains a stable error code and readable message.
- [SQL safety](./security.md) describes parameter binding, literal-only SQL, and the supported query subset.

Builds and the Language Server validate against the local snapshot without opening a database connection. Runtime calls use the configured SQLite database. Recoverable failures use `Result`, never `throws`.
