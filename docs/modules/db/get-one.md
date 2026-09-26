---
title: getOne
description: Read one SQLite row with an explicit result interface.
---

# db.getOne

<SignatureBlock>getOne&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;DbOne&lt;T&gt;, DbError&gt;</SignatureBlock>

`db.getOne<T>` accepts a SQL string literal, an array literal of parameter expressions, and an explicitly named interface type. It supports the validated `SELECT` subset documented by the schema snapshot. When a row matches, `DbOne.value` contains the decoded row. When no row matches, `DbOne.value` is empty. Connection and decoding failures return `Err(DbError)`.

```tyrus
import { db } from "tyrus:db";

interface DbExample {
    id: i64;
    label: string;
}

const main = (): void => {
    const id: i64 = 1;
    const result = db.getOne<DbExample>("SELECT id, label FROM db_examples WHERE id = ?", [id]);
    match (result) {
        Ok(row) => { print(row.value?.label ?? "No row"); } // Ada
        Err(error) => { printError(error.code); }
    }
};
```

The compiler validates selected columns, aliases, parameter count, and parameter types against the local schema snapshot. A query with no matching rows is a successful result, distinct from an `Err` database failure.
