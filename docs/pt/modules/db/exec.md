---
title: exec
description: Execute uma alteração SQLite parametrizada.
---

# db.exec

<SignatureBlock>function exec(sql: string, parameters: unknown[]): Result<ExecResult, DbError></SignatureBlock>

`db.exec` recebe um literal de string SQL e um literal de array com as expressões dos parâmetros. Aceita `INSERT`, `UPDATE` ou `DELETE` em uma única tabela. Use um `?` para cada valor. `UPDATE` e `DELETE` exigem `WHERE`. O compilador confere o comando, os nomes das colunas, a quantidade e os tipos dos parâmetros com o snapshot local. SQL dinâmico é recusado nessa API.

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

Execute `tyrus db introspect` após alterar o schema do banco. Em runtime, os parâmetros são vinculados separadamente do comando SQL. Um valor opcional ausente é vinculado como SQL `NULL` quando a coluna aceita nulos. Trate `Err(error)` para falhas de conexão, restrição e execução.
