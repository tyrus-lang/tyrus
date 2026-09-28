---
title: query
description: Execute typed SQLite queries and parameterized mutations.
---

# db.query

<SignatureBlock>query&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;T[], DbError&gt;</SignatureBlock>

<SignatureBlock>query(sql: string, parameters: unknown[]): Result&lt;ExecResult, DbError&gt;</SignatureBlock>

`db.query<T>` executes a validated `SELECT` and decodes each returned row into the explicitly named interface `T`. A query with no matching rows returns an empty array. For `INSERT`, `UPDATE`, and `DELETE`, call `db.query` without a type argument; it returns `ExecResult` with the affected-row count and last inserted row ID.

`COUNT`, `SUM`, `AVG`, `MIN`, and `MAX` are supported in `SELECT`. See [SQL aggregates](./aggregates.md) for result types, aliases, examples, and empty-result behavior.

Inside a `db.query` string, the Language Server completes aggregate expressions, SQL clauses, tables, and columns from the local schema snapshot. Hover over a table or column to see its schema, or over an aggregate name to see its signature and result behavior.

To inspect a query in the editor, place the cursor inside its SQL string, open Code Actions, and choose **Explain SQL query**. The result includes normalized SQL, parameter types with values hidden, and result fields; it validates against the local snapshot without opening a database connection. Editor explanations accept SQL strings up to 64 KiB.

Inner and outer joins require result fields to reflect which side may be absent. See [SQL joins](./joins.md).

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
