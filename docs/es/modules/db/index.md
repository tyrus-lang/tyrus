---
title: Base de datos
description: SQL y ORM/ODM para SQLite, PostgreSQL y MySQL con snapshots offline del schema.
---

# tyrus:db

`tyrus:db` ofrece operaciones SQL relacionales para SQLite, PostgreSQL y MySQL con validación offline del schema. Todas las operaciones SQL y ORM/ODM son asíncronas: usa `await` y trata su `Promise<Result<..., DbError>>`. Configura `database` en `tyrus.json` y proporciona un snapshot local del schema antes de compilar. La introspección SQLite y los comandos de migración se describen en [Comandos de schema de la base](/es/tooling/cli#comandos-del-schema-de-la-base).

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
- [Modelos de base de datos](./models.md) declaran y validan mapeos explícitos de tablas y columnas relacionales.
- [Migraciones](./migrations.md) explica cómo generar, revisar y aplicar migraciones de schema y seeds.
- [Joins SQL](./joins.md) describen los joins internos y externos y los campos opcionales que requieren en el resultado.
- [Agregaciones](./aggregates.md) describen las proyecciones agregadas, los tipos de resultado y el comportamiento sin coincidencias.
- [`ExecResult`](./exec-result.md) informa las filas afectadas y el ID de la última inserción.
- [`DbError`](./errors.md) contiene un código de error estable y un mensaje legible.
- [Seguridad SQL](./security.md) describe la vinculación de parámetros, el SQL solo literal y el subconjunto de consultas admitido.

## Base de datos integrada y backends de servidor

Tyrus admite SQLite, PostgreSQL y MySQL para operaciones SQL y ORM en runtime mediante la misma API de modelos. MongoDB aún no tiene un controlador de runtime. El motor SQLite se incluye en las aplicaciones nativas de Tyrus, por lo que los desarrolladores y los usuarios de la aplicación no necesitan instalar SQLite por separado ni ejecutar un servidor de base de datos. La aplicación lee y escribe un archivo SQLite independiente; por eso, el directorio debe permitir la escritura y el archivo debe incluirse en el plan de copias de seguridad. [Descripción general de SQLite](https://www.sqlite.org/about.html)

Los servidores PostgreSQL y MySQL permanecen fuera de la aplicación. Configura `database.backend` como `postgresql` o `mysql` y asigna a `database.connectionEnv` el nombre de la variable de entorno que contiene la URL de conexión; no se acepta `urlEnv` como alias. En runtime, Tyrus lee esa variable del entorno del proceso o del archivo configurado mediante `security.envFile`; la URL no se incluye en el programa generado ni se escribe en diagnósticos. El bloque opcional `database.pool` acepta `maxConnections` (1–100), `connectTimeoutMs` y `acquireTimeoutMs` (1–120.000 cada uno), e `idleTimeoutMs` y `maxLifetimeMs` (1–86.400.000 cada uno). Los valores predeterminados son 10 conexiones, 10.000 ms, 5.000 ms, 30.000 ms y 1.800.000 ms, respectivamente. SQLite rechaza este bloque y MongoDB todavía no lo admite porque no hay un driver disponible. Las conexiones de servidor exigen por defecto la verificación del certificado TLS y del hostname (`sslmode=verify-full` en PostgreSQL y `ssl-mode=VERIFY_IDENTITY` en MySQL); un modo explícitamente más débil se rechaza con `ERR_DB_TLS_CONFIGURATION`.

PostgreSQL admite actualmente booleanos, enteros con signo, números de punto flotante, texto y bytes. MySQL admite `SMALLINT`, `INT`, `BIGINT`, números de punto flotante, texto y bytes; las columnas de resultado MySQL `TINYINT` y `BOOLEAN` todavía no son compatibles. Las inclusiones de relaciones solo funcionan con SQLite; PostgreSQL y MySQL devuelven `ERR_DB_FEATURE_UNSUPPORTED` para ellas. Los valores sin signo que superen el rango de 64 bits con signo y los tipos nativos fuera de estos mapeos devuelven un `DbError` recuperable. La introspección del schema, la comprobación de diferencias y los comandos de migración siguen siendo exclusivos de SQLite. El build y el Language Server permanecen offline y usan el snapshot local configurado. Los errores recuperables usan `Result`, nunca `throws`.
