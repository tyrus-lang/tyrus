---
title: getMany
description: Lee y decodifica varias filas de SQLite.
---

# db.getMany

<SignatureBlock>getMany&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;T[], DbError&gt;</SignatureBlock>

`db.getMany<T>` recibe un literal de cadena SQL, un literal de array con las expresiones de los parámetros y el nombre explícito de una interfaz. Admite el subconjunto de `SELECT` validado por el snapshot del schema. Cada fila devuelta se decodifica asociando los nombres de las columnas del resultado con los campos de la interfaz. Una consulta sin filas coincidentes devuelve un array vacío.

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

El compilador valida las columnas seleccionadas, los alias, la cantidad y los tipos de los parámetros con el snapshot local del schema. Para `SELECT *`, la generación de código selecciona solo los campos declarados por `T`. Los fallos de conexión o de decodificación de filas devuelven `Err(DbError)`. Consulta [Seguridad SQL](./security.md) para conocer la vinculación de parámetros y las restricciones de consulta.
