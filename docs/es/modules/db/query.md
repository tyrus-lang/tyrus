---
title: query
description: Ejecuta consultas tipadas y mutaciones SQLite parametrizadas.
---

# db.query

<SignatureBlock>query&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;T[], DbError&gt;</SignatureBlock>

<SignatureBlock>query(sql: string, parameters: unknown[]): Result&lt;ExecResult, DbError&gt;</SignatureBlock>

`db.query<T>` ejecuta un `SELECT` validado y decodifica cada fila devuelta en la interfaz `T`, que debe indicarse explícitamente. Una consulta sin filas coincidentes devuelve un array vacío. Para `INSERT`, `UPDATE` y `DELETE`, llama a `db.query` sin argumento de tipo; devuelve `ExecResult` con la cantidad de filas afectadas y el ID de la última inserción.

`COUNT(*)` y `COUNT(column)` devuelven `i64`. `SUM(column)` admite `i64` o `f64` y devuelve el tipo opcional correspondiente. `AVG(column)` admite `i64` o `f64` y devuelve `f64?`. `MIN(column)` y `MAX(column)` admiten `i64`, `f64` o `string` y devuelven el tipo opcional correspondiente. Cada agregación requiere un alias explícito con `AS`, como `COUNT(*) AS total`. Se admiten varias proyecciones de agregación, pero no se pueden mezclar agregaciones y columnas normales porque `GROUP BY` todavía no se admite. Salvo `COUNT`, una agregación devuelve un opcional vacío cuando no coincide ningún valor.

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

El compilador valida el tipo de instrucción, las columnas seleccionadas, los alias, la cantidad y los tipos de los parámetros con el snapshot local del schema. El SQL debe ser un literal de cadena y los valores deben proporcionarse en un literal de array separado. Consulta [Seguridad SQL](./security.md) para el subconjunto de instrucciones admitido y las reglas de vinculación.
