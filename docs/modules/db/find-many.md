---
title: findMany
description: Query model records with checked, parameterized filters.
---

# findMany

Use `db.findMany<T>(filter)` to retrieve records from a declared `@model` interface. The method returns `Result<T[], DbError>` and applies the interface's physical table and column mappings.

Flat filter fields combine with `AND`. A scalar value means equality, as in `db.findMany<User>({ active: true })`. For comparisons, use a nested object with one or more of `eq`, `ne`, `gt`, `gte`, `lt`, and `lte`, such as `db.findMany<User>({ age: { gte: 18 } })`.

The compiler checks each field against the model and validates the generated query and parameter types against the local SQLite schema snapshot. Values bind through placeholders; table and column identifiers come only from the model declaration.

`findOne`, inserts, updates, deletes, `OR` groups, `in`, `like`, and pagination are not implemented yet. Use [`db.query<T>`](./query.md) for custom reads and mutations while those ORM operations remain pending.
