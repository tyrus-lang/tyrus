---
title: getMany
description: Read and decode multiple SQLite rows.
---

# db.getMany

<SignatureBlock>getMany&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;T[], DbError&gt;</SignatureBlock>

`db.getMany<T>` accepts a SQL string literal, an array literal of parameter expressions, and an explicitly named interface type. It supports the validated `SELECT` subset documented by the schema snapshot. Each returned row is decoded by matching result column names to interface fields. A query with no matching rows returns an empty array.

```tyrus
import { db } from "tyrus:db";

interface DbExample {
    id: i64;
    label: string;
}

const main = (): void => {
    const minimumId: i64 = 1;
    const result = db.getMany<DbExample>("SELECT * FROM db_examples WHERE id >= ? ORDER BY id", [minimumId]);
    match (result) {
        Ok(rows) => { print(rows.length); } // 1
        Err(error) => { printError(error.code); }
    }
};
```

The compiler validates the selected columns, aliases, parameter count, and parameter types against the local schema snapshot. For `SELECT *`, code generation selects only the fields declared by `T`. Runtime connection or row-decoding failures return `Err(DbError)`. See [SQL safety](./security.md) for parameter binding and query restrictions.
