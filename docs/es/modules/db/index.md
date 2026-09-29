---
title: Base de datos
description: Snapshots de schema SQLite y API tyrus:db.
---

# tyrus:db

`tyrus:db` ofrece comandos SQLite con validación offline del schema. Todas las operaciones SQL y ORM/ODM son asíncronas: usa `await` y trata su `Promise<Result<..., DbError>>`. Configura `database` en `tyrus.json`, crea el schema de la base y ejecuta `tyrus db introspect` antes de compilar. Consulta [Comandos de schema de la base](/es/tooling/cli#comandos-del-schema-de-la-base).

## API disponible

- [`db.query<T>`](./query.md) ejecuta un `SELECT` validado y devuelve `Promise<Result<T[], DbError>>`; las mutaciones SQL usan la misma función y devuelven `Promise<Result<ExecResult, DbError>>`.
- [`Model.findMany(filter)`](./find-many.md)
- [`Model.findOne(filter)`](./find-one.md) devuelve un registro coincidente o un valor de ausencia tipado mediante un filtro tipado y parametrizado.
- [`Model.insertOne(data)`](./insert-one.md) inserta un registro del modelo y devuelve `Promise<Result<ExecResult, DbError>>`.
- [`Model.insertMany(rows)`](./insert-many.md) inserta un lote limitado de registros del modelo y devuelve `Promise<Result<ExecResult, DbError>>`.
- [`Model.updateOne(filter, changes)`](./update-one.md) actualiza un registro identificado por un campo único.
- [`Model.updateMany(filter, changes)`](./update-many.md) actualiza todos los registros que coinciden con un filtro no vacío.
- [`Model.deleteOne(filter)`](./delete-one.md) elimina un registro identificado por un campo único.
- [`Model.deleteMany(filter)`](./delete-many.md) elimina todos los registros que coinciden con un filtro no vacío.
- [`Model.count(filter)`](./count.md) devuelve la cantidad de registros coincidentes como `Promise<Result<u64, DbError>>` y acepta `{}` para contar todos los registros.
- [`Page<T>`](./page.md) documenta el tipo de resultado de paginación, que debe importarse explícitamente.
- [Modelos de base de datos](./models.md) declaran y validan mapeos explícitos de tablas y columnas SQLite.
- [Migraciones](./migrations.md) explica cómo generar, revisar y aplicar migraciones de schema y seeds.
- [Joins SQL](./joins.md) describen los joins internos y externos y los campos opcionales que requieren en el resultado.
- [Agregaciones](./aggregates.md) describen las proyecciones agregadas, los tipos de resultado y el comportamiento sin coincidencias.
- [`ExecResult`](./exec-result.md) informa las filas afectadas y el ID de la última inserción.
- [`DbError`](./errors.md) contiene un código de error estable y un mensaje legible.
- [Seguridad SQL](./security.md) describe la vinculación de parámetros, el SQL solo literal y el subconjunto de consultas admitido.

## Base de datos integrada y backends de servidor

Actualmente, Tyrus solo admite SQLite. El motor SQLite se incluye en las aplicaciones nativas de Tyrus, por lo que los desarrolladores y los usuarios de la aplicación no necesitan instalar SQLite por separado ni ejecutar un servidor de base de datos. La aplicación lee y escribe un archivo SQLite independiente; por eso, el directorio debe permitir la escritura y el archivo debe incluirse en el plan de copias de seguridad de la aplicación. SQLite está diseñado como un motor de base de datos pequeño, integrado en el proceso y sin servidor. [Descripción general de SQLite](https://www.sqlite.org/about.html)

MySQL, PostgreSQL y MongoDB todavía no están disponibles como backends. El diseño previsto es incluir los controladores de conexión y la integración ORM/ODM en el runtime de Tyrus, manteniendo cada servidor de base de datos fuera de la aplicación. El desarrollador es responsable de aprovisionar y operar el servidor, localmente o mediante un servicio administrado, y de configurar la aplicación Tyrus publicada para que pueda acceder a él. Quienes usan la aplicación no instalan ni configuran un servidor de base de datos.

El build y el Language Server validan el snapshot local sin abrir una conexión a la base. Las llamadas en runtime usan la base SQLite configurada. Los errores recuperables usan `Result`, nunca `throws`.
