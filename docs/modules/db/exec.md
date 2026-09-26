---
title: exec
description: Execute a parameterized SQLite data change.
---

# db.exec

<SignatureBlock>function exec(sql: string, parameters: unknown[]): Result<ExecResult, DbError></SignatureBlock>

`db.exec` accepts a SQL string literal and an array literal of parameter expressions. It supports a single-table `INSERT`, `UPDATE`, or `DELETE`. Use one `?` for each value. `UPDATE` and `DELETE` require a `WHERE` clause. The compiler checks the statement, column names, parameter count, and parameter types against the local schema snapshot. It rejects dynamic SQL in this API.

```tyrus
import * as db from "tyrus:db";
import { DbError, ExecResult } from "tyrus:db";

const main = (): void => {
    const result = db.exec("INSERT INTO users (name) VALUES (?)", ["Ada"]);
    match (result) {
        Ok(value) => { print(value.rowsAffected); } // 1
        Err(error) => { printError(error.code); }
    }
};
```

Use `tyrus db introspect` after changing the database schema. At runtime, SQL parameters are bound separately from the statement. An absent optional value binds as SQL `NULL` when the target column is nullable. Handle `Err(error)` for connection, constraint, and execution failures.
