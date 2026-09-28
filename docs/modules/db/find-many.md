---
title: findMany
description: Query model records with checked, parameterized filters.
---

# findMany

Import an exported `@model` interface and call `Model.findMany(filter)` to retrieve its records. The method returns `Result<Model[], DbError>` and applies the model's physical table and column mappings.

Flat filter fields combine with `AND`. A scalar value means equality, as in `User.findMany({ active: true })`. For comparisons, use a nested object with one or more of `eq`, `ne`, `gt`, `gte`, `lt`, and `lte`, such as `User.findMany({ age: { gte: 18 } })`.

Use `or` with a nonempty array of filter objects to match any alternative. Fields in each object combine with `AND`, the objects combine with `OR`, and fields beside `or` still combine with the whole group using `AND`.

Use `in` with a nonempty array to match any listed value, and `like` with a string pattern to use SQLite `LIKE` matching. All values remain parameters and are checked against the selected model column.

This example assumes the model declares `active`, `age`, and `role` fields.

<!-- @include: ../../.fragments/modules/db/find-many/or-filter.md -->

The compiler checks each field against the model and validates the generated query and parameter types against the local SQLite schema snapshot. Values bind through placeholders; table and column identifiers come only from the model declaration.

`findOne`, inserts, updates, deletes, and pagination are not implemented yet. Use [`db.query<T>`](./query.md) for custom reads and mutations while those ORM operations remain pending.
