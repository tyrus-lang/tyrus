---
title: insertMany
description: Insert a bounded batch of model records atomically.
---

# Model.insertMany

Call `User.insertMany(rows)` on an imported model to insert multiple records in one SQL statement. Every row must provide the same field names in the same order. Values are bound as parameters, and a constraint failure rejects the statement with a recoverable `DbError`.

The return type is `Promise<Result<ExecResult, DbError>>`; await it before using the `Result`. A batch must contain between 1 and 500 rows and cannot exceed the conservative Tyrus limit of 999 bound parameters. The effective row limit is `min(500, floor(999 / fieldCount))`; for example, rows with six supplied fields allow at most 166 records per call.

Required non-null columns without a database default must be supplied in every row. Nullable columns, columns with a default in the local database snapshot, and the model's single `@id` primary key may be omitted. An omitted primary key is generated only when the configured database table schema defines an identity or default for it.

This fragment assumes an imported `User` model with an `email` field.

<!-- @include: ../../.fragments/modules/db/insert-many/example.md -->

Use [`Model.insertOne(data)`](./insert-one.md) when inserting one record.
