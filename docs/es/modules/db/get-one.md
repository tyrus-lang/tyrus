---
title: getOne
description: Lee una fila SQLite con una interfaz de resultado explícita.
---

# db.getOne

<SignatureBlock>getOne&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;DbOne&lt;T&gt;, DbError&gt;</SignatureBlock>

`db.getOne<T>` recibe un literal de cadena SQL, un literal de array con las expresiones de los parámetros y el nombre explícito de una interfaz. Admite el subconjunto de `SELECT` validado por el snapshot del schema. Cuando una fila coincide con la consulta, `DbOne.value` contiene la fila decodificada. Cuando no coincide ninguna fila, `DbOne.value` queda vacío. Los fallos de conexión y decodificación devuelven `Err(DbError)`.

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

El compilador valida las columnas seleccionadas, los alias, la cantidad y los tipos de los parámetros con el snapshot local del schema. Una consulta sin filas coincidentes es un resultado exitoso, distinto de un `Err` por un fallo en la base.
