---
title: Models
description: Declare SQLite table and column mappings on interfaces.
---

# Database models

Mark an interface with `@model("table_name")` to associate it with one SQLite table. Export the model from its module and import it where needed; the import makes model operations such as `User.findMany(filter)` available on that model's type name.

<!-- @include: ../../.fragments/modules/db/models/example.md -->

`@id` identifies the model's single primary-key field. `@column("physical_name")` maps an interface field to a differently named database column; without it, the field and column names must match. `@unique` requires a matching single-column unique constraint or unique index. `@default(value)` requires one literal compatible with the field type and declares the column default; the mapped SQLite column must already have a default expression. `@foreignKey("teams", "id")` declares a single-column reference and must match a SQLite foreign-key constraint. Each database column can map to only one interface field. Model metadata may omit parentheses when it takes no value, while validator decorations keep parentheses, as in `@email()`.

Column nullability comes from the model field's type: `name: string` maps to a `NOT NULL` column, while `name: string?` maps to a nullable column. The `?` in `name?: string` marks the interface property as omittable; it does not mean the database column accepts `NULL`. Use `string?` to model a nullable database column. `@notNull()` is a validator decoration that checks an optional value at runtime, not model metadata for declaring a database constraint, so it is unnecessary to describe a `NOT NULL` model column.

When a local schema snapshot is available, the compiler checks that the table and mapped columns exist, their logical types and nullability match, the id field corresponds to the single-column primary key, unique declarations match the database constraints, defaults exist, and foreign-key declarations match the database relationship. `db.query<User>("SELECT * FROM users", [])` expands mapped physical columns with aliases for the interface field names. For explicit projections, use `AS` to match the interface fields. Supported logical types are `boolean`, `bytes`, `f64`, `i64`, `string`, and `u64`; `f32`, `i32`, and `u32` fields map to their wider database types. Nullable columns must use an optional field type such as `string?`.

Model operations generate parameterized SQL from declared model metadata. `Model.insertOne(data)` inserts one row. `Model.insertMany(rows)` inserts 1 to 500 rows in one statement, requires the same fields in the same order for every row, and uses a conservative Tyrus limit of 999 bound values. The effective row limit is the lower of 500 and `floor(999 / fieldCount)`: a model with six inserted fields accepts at most 166 rows per call. A larger batch is rejected before execution. `Model.updateMany(filter, changes)` and `Model.deleteMany(filter)` affect all matching rows. Every update and delete requires a non-empty filter, and updates cannot change the `@id` field. `Model.updateOne` and `Model.deleteOne` require an equality condition on a field marked `@id` or `@unique`, so they cannot affect multiple rows. Each mutation returns `Promise<Result<ExecResult, DbError>>` and must be awaited; database constraint failures remain recoverable errors.

Insert objects may omit nullable columns and columns that have a default in the database snapshot. They may also omit the single `@id` primary key; SQLite generates it when the table schema supports that behavior, otherwise the insert returns a recoverable `DbError`. Omitting another required column without a database default is rejected during compilation. `@default(value)` currently validates the literal type and requires a database default; generating the database schema from model declarations is still pending.

All mutation values are bound parameters. Field and table identifiers come from the model declaration, and unknown fields, empty changes, empty batches, inconsistent batch fields, oversized batches, and unsafe single-row filters are rejected before execution.
Use [`Model.findOne(filter)`](./find-one.md) for a single optional model result, [`Model.findMany(filter)`](./find-many.md) for a typed list, [`Model.count(filter)`](./count.md) for the number of matching records, and [`db.query<T>`](./query.md) for custom queries. Numbered and cursor pagination are available only on `Model.findMany` through its pagination options.
