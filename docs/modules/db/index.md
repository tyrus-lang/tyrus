---
title: Database
description: SQL and ORM/ODM for SQLite, PostgreSQL, and MySQL with offline schema snapshots.
---

# tyrus:db

`tyrus:db` provides relational SQL statements for SQLite, PostgreSQL, and MySQL with offline schema validation. Every SQL and ORM/ODM operation is asynchronous: use `await` and handle its `Promise<Result<..., DbError>>`. Configure `database` in `tyrus.json` and provide a local schema snapshot before building. SQLite introspection and migration commands are documented in [Database schema commands](/tooling/cli#database-schema-commands).

## Available API

- [`db.query<T>`](./query.md) executes a validated `SELECT` and returns `Promise<Result<T[], DbError>>`; SQL mutations use the same function and return `Promise<Result<ExecResult, DbError>>`.
- [`Model.findMany(filter)`](./find-many.md)
- [`Model.findOne(filter)`](./find-one.md) returns one matching record or a typed absent value using a typed, parameterized filter.
- [`Model.insertOne(data)`](./insert-one.md) inserts one model record and returns `Promise<Result<ExecResult, DbError>>`.
- [`Model.insertMany(rows)`](./insert-many.md) inserts a bounded batch of model records and returns `Promise<Result<ExecResult, DbError>>`.
- [`Model.updateOne(filter, changes)`](./update-one.md) updates a row identified by a unique field.
- [`Model.updateMany(filter, changes)`](./update-many.md) updates every row matching a non-empty filter.
- [`Model.deleteOne(filter)`](./delete-one.md) deletes a row identified by a unique field.
- [`Model.deleteMany(filter)`](./delete-many.md) deletes every row matching a non-empty filter.
- [`Model.count(filter)`](./count.md) returns the number of matching records as `Promise<Result<u64, DbError>>` and accepts `{}` to count all records.
- [`Page<T>`](./page.md) documents the explicitly imported pagination result type.
- [Database models](./models.md) declare and validate explicit relational table and column mappings.
- [Migrations](./migrations.md) explain how to generate, review, and apply schema migrations and seeds.
- [SQL joins](./joins.md) describe inner and outer joins and the optional result fields they require.
- [Aggregates](./aggregates.md) describes aggregate projections, result types, and empty-result behavior.
- [`ExecResult`](./exec-result.md) reports affected rows and the last inserted row ID.
- [`DbError`](./errors.md) contains a stable error code and readable message.
- [SQL safety](./security.md) describes parameter binding, literal-only SQL, and the supported query subset.

## Embedded database and server backends

Tyrus supports SQLite, PostgreSQL, and MySQL for runtime SQL and ORM operations through the same model API. MongoDB does not have a runtime driver yet. The SQLite engine is bundled into native Tyrus applications, so developers and application users do not need to install SQLite separately or run a database server. The application reads and writes a separate SQLite database file, so its directory must be writable and the file must be included in the application's backup plan. [SQLite overview](https://www.sqlite.org/about.html)

PostgreSQL and MySQL servers remain external to the application. Configure `database.backend` as `postgresql` or `mysql` and set `database.connectionEnv` to the name of the environment variable containing the connection URL; `urlEnv` is not accepted as an alias. Tyrus reads that variable at runtime from the process environment or the file configured by `security.envFile`; the URL is not embedded in the generated program or written to diagnostics. The optional `database.pool` block accepts `maxConnections` (1–100), `connectTimeoutMs` and `acquireTimeoutMs` (1–120,000 each), and `idleTimeoutMs` and `maxLifetimeMs` (1–86,400,000 each). Defaults are 10 connections, 10,000 ms, 5,000 ms, 30,000 ms and 1,800,000 ms, respectively. SQLite rejects this block, and MongoDB does not support it until a driver is available. Server connections require TLS certificate and hostname verification by default (`sslmode=verify-full` for PostgreSQL and `ssl-mode=VERIFY_IDENTITY` for MySQL); an explicitly weaker mode is rejected with `ERR_DB_TLS_CONFIGURATION`.

PostgreSQL currently supports booleans, signed integers, floating-point numbers, text, and bytes. MySQL currently supports `SMALLINT`, `INT`, `BIGINT`, floating-point numbers, text, and bytes; MySQL `TINYINT` and `BOOLEAN` result columns are not supported yet. Relation includes are currently SQLite-only; PostgreSQL and MySQL return `ERR_DB_FEATURE_UNSUPPORTED` for them. Unsigned values above the signed 64-bit range and backend-native types outside these mappings return a recoverable `DbError`. Schema introspection, schema drift checks, and migration commands remain SQLite-only. Builds and the Language Server remain offline and use the configured local snapshot. Recoverable failures use `Result`, never `throws`.
