---
title: query
description: Execute typed SQLite queries and parameterized mutations.
---

# db.query

<SignatureBlock>query&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;T[], DbError&gt;</SignatureBlock>

<SignatureBlock>query(sql: string, parameters: unknown[]): Result&lt;ExecResult, DbError&gt;</SignatureBlock>

`db.query<T>` executes a validated `SELECT` and decodes each returned row into the explicitly named interface `T`. A query with no matching rows returns an empty array. For `INSERT`, `UPDATE`, and `DELETE`, call `db.query` without a type argument; it returns `ExecResult` with the affected-row count and last inserted row ID.

`COUNT(*)` and `COUNT(column)` return `i64`. `SUM(column)` accepts `i64` or `f64` and returns the corresponding optional type. `AVG(column)` accepts `i64` or `f64` and returns `f64?`. `MIN(column)` and `MAX(column)` accept `i64`, `f64`, or `string` and return the corresponding optional type. Every aggregate requires an explicit `AS` alias, such as `COUNT(*) AS total`. Multiple aggregate projections are supported, but aggregates and plain columns cannot be mixed because `GROUP BY` is not supported yet. Except for `COUNT`, an aggregate returns an empty optional when no values match.

```tyrus
import { db } from "tyrus:db";

interface DbExample {
    id: i64;
    label: string;
}

const main = (): void => {
    const id: i64 = 1;
    const updated = db.query("UPDATE db_examples SET label = ? WHERE id = ?", ["Ada", id]);
    match (updated) {
        Ok(result) => { print(result.rowsAffected); } // 1
        Err(error) => { printError(error.code); }
    }
    const selected = db.query<DbExample>("SELECT * FROM db_examples WHERE id = ?", [id]);
    match (selected) {
        Ok(rows) => { print(rows.length); } // 1
        Err(error) => { printError(error.code); }
    }
};
```

The compiler validates the statement kind, selected columns, aliases, parameter count, and parameter types against the local schema snapshot. SQL must be a string literal and values must be supplied in a separate array literal. See [SQL safety](./security.md) for the supported statement subset and binding rules.
