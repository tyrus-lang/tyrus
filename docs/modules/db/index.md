---
title: Database
description: SQLite schema snapshots and the current tyrus:db API surface.
---

# tyrus:db

`tyrus:db` is the native database module. SQLite schema tooling is available through the CLI. See [Database schema commands](/tooling/cli#database-schema-commands) for project configuration, `tyrus db introspect`, and `tyrus db check`.

## API status

The recoverable error contract is [`DbError`](./errors.md), with a stable `code` and readable `message`. Database failures use `Result` and do not use `throws`. The typed SQL query API is being implemented in stages. Builds and the Language Server use local schema snapshots and do not connect to the database.
