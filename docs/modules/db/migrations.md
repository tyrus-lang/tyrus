---
title: Migrations
description: Generate and review database migrations, and apply SQL backend migrations and named seeds.
---

# Database migrations

Tyrus migrations are numbered SQL files reviewed by the developer before application. Builds and normal database connections never create or apply migrations automatically. See [Database schema commands](../../tooling/cli.md#database-schema-commands) for the full CLI reference.

## Generate and review

`tyrus db migrate generate <name>` creates an initial migration from project Models when the configured database does not exist. Generated migrations validate every `@foreignKey` against the project Models for an initial schema or the current SQLite catalog for incremental changes. Initial migrations also require matching Model field types; incremental migrations check compatible SQLite type affinity. Both verify target table, columns, and uniqueness, including composite keys and unique indexes, in the replayed SQLite schema. SQLite identifier matching is case-insensitive during snapshot validation, while the snapshot preserves the spelling reported by the database. For an existing database, it requires a current schema snapshot and can create tables for new Models, add nullable columns or columns with literal defaults, and rebuild a table when a Model removes columns or changes primary-key, `@unique`, or outgoing foreign-key constraints. Rebuilds copy retained values and restore custom indexes, table triggers, and views from SQLite's schema catalog. Before saving generated SQL, the CLI replays it against an in-memory copy of the SQLite schema and validates the resulting views and triggers; unrelated views and triggers do not block a column removal, but dependencies that break or refer to a removed trigger field require a manually authored migration. Generation is also refused when a removed column is used by an index, another table references the table being rebuilt, or simultaneous additions prevent safe preservation. Applying a changed key or foreign-key constraint can fail when existing rows violate it; the SQLite transaction then rolls back. Changes to existing column definitions require a manually authored migration. The command writes a numbered SQL file and never changes the database. Names such as `initial_schema` below are examples; replace them with a descriptive name for your migration or seed.

Model migration matching follows SQLite's case-insensitive rules for table and column names, including foreign-key targets and physical column mappings. Two Models or fields cannot map to names that differ only by case.

## Typical workflow

For an existing SQL database, edit the Model, compare it with the live database and current snapshot, generate a migration, review the numbered SQL file under `db/migrations/`, then apply it and refresh the snapshot. PostgreSQL and MySQL generate new Model tables and safe additive columns; changes that alter or remove existing definitions require a manually authored migration. In the example below, `add_profile` is a name chosen by the developer. For a new database, generate an initial migration from the Models, review and apply it, then run `tyrus db introspect` to create the snapshot.

<!-- @include: ../../.fragments/modules/db/migrations/workflow.md -->

<!-- @include: ../../.fragments/modules/db/migrations/commands.md -->

Inspect and edit generated SQL before applying it. SQLite type mappings that can lose values are rejected; `u8[]` model fields map to SQLite `BLOB` columns and the logical snapshot type `bytes`. After a migration changes the schema, run `tyrus db introspect` to refresh the local snapshot used by the compiler and Language Server. PostgreSQL and MySQL snapshots include visible base tables, columns, native column types, table engines where available, keys, indexes, foreign keys, and triggers; the snapshot stores a hashed target identifier without connection credentials.

## Apply and track migrations

`tyrus db migrate status` lists applied and pending files without changing SQLite, PostgreSQL, or MySQL. `tyrus db migrate apply` applies PostgreSQL migrations in one transaction and records each file's checksum in `_tyrus_migrations`; MySQL records a `started` recovery state before each migration because DDL may commit implicitly. Concurrent PostgreSQL application uses a transaction-scoped advisory lock, and MySQL uses a named lock. PostgreSQL rolls back a failed batch. If a MySQL migration fails, inspect the database and migration file before retrying; the incomplete history entry blocks automatic reapplication. Applied files cannot be edited or removed, and there is no automatic downgrade command.

## PostgreSQL and MySQL Model migrations

For PostgreSQL and MySQL, `tyrus db migrate generate <name>` creates an initial migration from the project's Models without connecting to the database. Once migrations exist, incremental generation connects to the configured server, verifies that its schema matches the snapshot, and can create new Model tables or add columns to existing Models. Added columns must be nullable or have a literal default. A new `@unique` column is supported only when optional and without a default; an outgoing `@foreignKey` column is supported for optional PostgreSQL or MySQL fields without defaults when its target table, unique key, and compatible type exist in the snapshot; MySQL also requires InnoDB on both tables and matching signed integer types recorded by introspection. Adding primary keys, removing columns, changing existing types, nullability or defaults, changing existing foreign keys, and using `@timestamps` on an existing Model require a manually authored migration. Existing Model columns with defaults or foreign-key metadata are conservatively rejected for incremental generation. The generator supports signed integer, floating-point, text and byte-array fields, required and optional fields, literal defaults supported by the backend, primary keys, unique constraints and validated `@foreignKey` relationships for new tables. PostgreSQL integer primary keys receive identity generation; MySQL integer primary keys receive `AUTO_INCREMENT`, and generated MySQL tables use InnoDB. The generator refuses unsupported types and MySQL text or binary keys/defaults. Use `tyrus db migrate create <name>` to create a backend-labeled SQL file for a manually authored follow-up migration. `status`, `apply`, `introspect`, `check`, and live-schema `diff` also support PostgreSQL and MySQL. Read-only Model-to-snapshot comparison supports SQLite, PostgreSQL, and MySQL; destructive or in-place Model migration generation remains SQLite-only.

## Seeds

Named SQL seeds live in `db/seeds/` and use `tyrus db seed create`, `status`, and `apply`. Apply migrations before seeds. The CLI records each applied seed and rejects changes to its checksum; use a new seed file for later data changes. Make seed statements idempotent because a failed batch can be retried.
