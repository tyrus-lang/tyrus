---
title: Models
description: Declare SQLite table and column mappings on interfaces.
---

# Database models

Mark an interface with `@model("table_name")` to associate it with one SQLite table. Export the model from its module and import it where needed; the import makes model operations such as `User.findMany(filter)` available on that model's type name.

<!-- @include: ../../.fragments/modules/db/models/example.md -->

`@id` identifies the model's single primary-key field. `@column("physical_name")` maps an interface field to a differently named database column; without it, the field and column names must match. `@unique` requires a matching single-column unique constraint or unique index. `@default` marks a field whose database column has a default expression. `@foreignKey("teams", "id")` declares a single-column reference and must match a SQLite foreign-key constraint. Each database column can map to only one interface field.

When a local schema snapshot is available, the compiler checks that the table and mapped columns exist, their logical types and nullability match, the id field corresponds to the single-column primary key, unique declarations match the database constraints, defaults exist, and foreign-key declarations match the database relationship. `db.query<User>("SELECT * FROM users", [])` expands mapped physical columns with aliases for the interface field names. For explicit projections, use `AS` to match the interface fields. Supported logical types are `boolean`, `bytes`, `f64`, `i64`, `string`, and `u64`; `f32`, `i32`, and `u32` fields map to their wider database types. Nullable columns must use an optional field type such as `string?`.

Relation loading, model-based single-row reads, and mutations are not implemented yet. Use [`Model.findMany(filter)`](./find-many.md) for typed model filters and [`db.query<T>`](./query.md) for custom reads and parameterized mutations.
