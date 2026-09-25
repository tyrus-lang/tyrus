---
title: Database
description: SQLite schema snapshots and the current tyrus:db API surface.
---

# tyrus:db

`tyrus:db` is the native database module. SQLite schema tooling is available through the CLI. See [Database schema commands](/tooling/cli#database-schema-commands) for project configuration, `tyrus db introspect`, and `tyrus db check`.

## API status

The only language-level export currently available is the [`DbError`](./errors.md) type, with a stable `code` and readable `message`. There are no callable database query functions available to tyrus programs yet. The planned `db.getOne<T>`, `db.getMany<T>`, and `db.exec` functions are being implemented in stages and will return `Result<T, DbError>`; they will not use `throws`. The developer-facing database operations available today are the `tyrus db introspect` and `tyrus db check` CLI commands. Builds and the Language Server use local schema snapshots and do not connect to the database.
