---
title: Database
description: SQLite schema snapshots and the tyrus:db API.
---

# tyrus:db

`tyrus:db` provides SQLite statements with offline schema validation. Every SQL and ORM/ODM operation is asynchronous: use `await` and handle its `Promise<Result<..., DbError>>`. Configure `database` in `tyrus.json`, create the database schema, and run `tyrus db introspect` before building. See [Database schema commands](/tooling/cli#database-schema-commands).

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
- [Database models](./models.md) declare and validate explicit SQLite table and column mappings.
- [Migrations](./migrations.md) explain how to generate, review, and apply schema migrations and seeds.
- [SQL joins](./joins.md) describe inner and outer joins and the optional result fields they require.
- [Aggregates](./aggregates.md) describes aggregate projections, result types, and empty-result behavior.
- [`ExecResult`](./exec-result.md) reports affected rows and the last inserted row ID.
- [`DbError`](./errors.md) contains a stable error code and readable message.
- [SQL safety](./security.md) describes parameter binding, literal-only SQL, and the supported query subset.

## Embedded database and server backends

Tyrus currently supports SQLite only. The SQLite engine is bundled into native Tyrus applications, so developers and application users do not need to install SQLite separately or run a database server. The application reads and writes a separate SQLite database file, so its directory must be writable and the file must be included in the application's backup plan. SQLite is designed as a small, in-process, serverless database engine. [SQLite overview](https://www.sqlite.org/about.html)

MySQL, PostgreSQL, and MongoDB are not available backends yet. The planned design is to include their connection drivers and ORM/ODM integration in the Tyrus runtime while keeping each database server external to the application. The developer is responsible for provisioning and operating the server, locally or through a managed service, and configuring the deployed Tyrus application to reach it. Users who access the application do not install or configure a database server.

Builds and the Language Server validate against the local snapshot without opening a database connection. Runtime calls use the configured SQLite database. Recoverable failures use `Result`, never `throws`.
