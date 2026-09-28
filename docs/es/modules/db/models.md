---
title: Models
description: Declara los mapeos de tablas y columnas SQLite en interfaces.
---

# Modelos de base de datos

Marca una interfaz con `@model("table_name")` para asociarla con una tabla SQLite. Exporta el modelo desde su módulo e impórtalo donde lo necesites; la importación habilita operaciones como `User.findMany(filter)` en el nombre de tipo del modelo.

<!-- @include: ../../../.fragments/modules/db/models/example.md -->

`@id` identifica el único campo de clave primaria del modelo. `@column("physical_name")` mapea un campo de la interfaz a una columna de la base de datos con otro nombre; sin esta anotación, los nombres del campo y la columna deben coincidir. `@unique` requiere una constraint o un índice único correspondiente a una sola columna. `@default` indica que la columna de la base de datos tiene una expresión default. `@foreignKey("teams", "id")` declara una referencia de una columna y debe coincidir con una constraint de clave foránea SQLite. Cada columna de la base de datos solo puede mapearse a un campo de la interfaz.

Cuando hay un snapshot local del schema, el compilador comprueba que existan la tabla y las columnas mapeadas, que coincidan los tipos lógicos y la nulabilidad, que el campo id corresponda a la clave primaria de una columna, que las declaraciones unique coincidan con las constraints de la base de datos, que existan los defaults y que las declaraciones de clave foránea coincidan con la relación de la base de datos. `db.query<User>("SELECT * FROM users", [])` expande las columnas físicas mapeadas con alias para los nombres de los campos de la interfaz. En las proyecciones explícitas, usa `AS` para que coincidan con los campos de la interfaz. Los tipos lógicos admitidos son `boolean`, `bytes`, `f64`, `i64`, `string` y `u64`; los campos `f32`, `i32` y `u32` se mapean a los tipos de base de datos más amplios correspondientes. Las columnas nullable deben usar un tipo opcional, como `string?`.

La carga de relaciones, las lecturas de un solo registro y las mutaciones por modelo todavía no están implementadas. Usa [`Model.findMany(filter)`](./find-many.md) para filtros tipados de modelo y [`db.query<T>`](./query.md) para lecturas personalizadas y mutaciones parametrizadas.
