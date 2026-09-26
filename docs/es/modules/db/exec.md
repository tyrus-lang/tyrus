---
title: exec
description: Ejecuta un cambio SQLite parametrizado.
---

# db.exec

<SignatureBlock>function exec(sql: string, parameters: unknown[]): Result<ExecResult, DbError></SignatureBlock>

`db.exec` recibe un literal de cadena SQL y un literal de array con las expresiones de los parámetros. Admite `INSERT`, `UPDATE` o `DELETE` en una sola tabla. Usa un `?` por valor. `UPDATE` y `DELETE` requieren `WHERE`. El compilador comprueba el comando, los nombres de columnas, la cantidad y los tipos de los parámetros con el snapshot local. Esta API rechaza SQL dinámico.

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

Ejecuta `tyrus db introspect` después de cambiar el schema de la base. En runtime, los parámetros se vinculan por separado del comando SQL. Un valor opcional ausente se vincula como SQL `NULL` cuando la columna admite nulos. Maneja `Err(error)` para fallos de conexión, restricciones y ejecución.
