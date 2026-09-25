---
title: Database
description: SQLite schema snapshots and database error contract for tyrus:db.
---

# tyrus:db

`tyrus:db` is the native database module. Its recoverable error contract is `DbError`, with a stable `code` and a readable `message`; database failures use `Result` and do not use `throws`.

SQLite schema tooling is available through the CLI. See [Database schema commands](/tooling/cli#database-schema-commands) for the project configuration, `tyrus db introspect`, and `tyrus db check`.

## DbError

`DbError` exposes the stable `code` and human-readable `message` fields for recoverable database failures. The typed SQL query API is being implemented in stages. Builds and the Language Server use local schema snapshots and do not connect to the database.
