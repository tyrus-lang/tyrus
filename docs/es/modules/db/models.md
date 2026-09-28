---
title: Models
description: Declara los mapeos de tablas y columnas SQLite en interfaces.
---

# Modelos de base de datos

Marca una interfaz con `@model("table_name")` para asociarla con una tabla SQLite. Exporta el modelo desde su módulo e impórtalo donde lo necesites; la importación habilita operaciones como `User.findMany(filter)` en el nombre de tipo del modelo.

<!-- @include: ../../../.fragments/modules/db/models/example.md -->

`@id` identifica el único campo de clave primaria del modelo. `@column("physical_name")` mapea un campo de la interfaz a una columna de la base de datos con otro nombre; sin esta anotación, los nombres del campo y la columna deben coincidir. `@unique` requiere una constraint o un índice único correspondiente a una sola columna. `@default` indica que la columna de la base de datos tiene una expresión default. `@foreignKey("teams", "id")` declara una referencia de una columna y debe coincidir con una constraint de clave foránea SQLite. Cada columna de la base de datos solo puede mapearse a un campo de la interfaz.

Cuando hay un snapshot local del schema, el compilador comprueba que existan la tabla y las columnas mapeadas, que coincidan los tipos lógicos y la nulabilidad, que el campo id corresponda a la clave primaria de una columna, que las declaraciones unique coincidan con las constraints de la base de datos, que existan los defaults y que las declaraciones de clave foránea coincidan con la relación de la base de datos. `db.query<User>("SELECT * FROM users", [])` expande las columnas físicas mapeadas con alias para los nombres de los campos de la interfaz. En las proyecciones explícitas, usa `AS` para que coincidan con los campos de la interfaz. Los tipos lógicos admitidos son `boolean`, `bytes`, `f64`, `i64`, `string` y `u64`; los campos `f32`, `i32` y `u32` se mapean a los tipos de base de datos más amplios correspondientes. Las columnas nullable deben usar un tipo opcional, como `string?`.

Las operaciones del modelo generan SQL parametrizado a partir de los metadatos declarados. `Model.insertOne(data)` inserta un registro. `Model.insertMany(rows)` inserta de 1 a 500 registros en una instrucción, exige los mismos campos en el mismo orden para cada registro y usa el límite conservador de 999 valores enlazados de Tyrus. El límite efectivo de registros es el menor entre 500 y `floor(999 / cantidadDeCampos)`: un modelo con seis campos insertados admite como máximo 166 registros por llamada. Un lote mayor se rechaza antes de la ejecución. `Model.updateMany(filter, changes)` y `Model.deleteMany(filter)` afectan todos los registros coincidentes. Cada actualización y eliminación requiere un filtro no vacío, y las actualizaciones no pueden cambiar el campo `@id`. `Model.updateOne` y `Model.deleteOne` requieren una condición de igualdad en un campo marcado con `@id` o `@unique`, de modo que no puedan afectar varios registros. Cada mutación devuelve `Result<ExecResult, DbError>`; los errores de constraints de la base de datos siguen siendo recuperables.

Todos los valores de mutación se enlazan como parámetros. Los identificadores de campos y tablas provienen de la declaración del modelo, y los campos desconocidos, cambios vacíos, lotes vacíos, campos inconsistentes entre registros, lotes demasiado grandes y filtros inseguros para operaciones de un solo registro se rechazan antes de la ejecución. `Model.findOne` y la paginación todavía no están implementados. Usa [`Model.findMany(filter)`](./find-many.md) para lecturas tipadas del modelo y [`db.query<T>`](./query.md) para consultas personalizadas.
