---
title: Base de datos
description: Snapshots de schema SQLite y API tyrus:db.
---

# tyrus:db

`tyrus:db` ofrece comandos SQLite con validación offline del schema. Configura `database` en `tyrus.json`, crea el schema de la base y ejecuta `tyrus db introspect` antes de compilar. Consulta [Comandos de schema de la base](/es/tooling/cli#comandos-del-schema-de-la-base).

## API disponible

- [`db.query<T>`](./query.md) ejecuta un `SELECT` validado y devuelve `Result<T[], DbError>`; las mutaciones SQL usan la misma función y devuelven `Result<ExecResult, DbError>`.
- [`db.findMany<T>`](./find-many.md) consulta registros de modelos con filtros tipados y parametrizados.
- [Modelos de base de datos](./models.md) declaran y validan mapeos explícitos de tablas y columnas SQLite.
- [Joins SQL](./joins.md) describen los joins internos y externos y los campos opcionales que requieren en el resultado.
- [`COUNT`, `SUM`, `AVG`, `MIN`, `MAX`](./aggregates.md) describen las proyecciones agregadas, los tipos de resultado y el comportamiento sin coincidencias.
- [`DbOne<T>`](./db-one.md) es el wrapper de fila opcional reservado para operaciones ORM de resultado único.
- [`ExecResult`](./exec-result.md) informa las filas afectadas y el ID de la última inserción.
- [`DbError`](./errors.md) contiene un código de error estable y un mensaje legible.
- [Seguridad SQL](./security.md) describe la vinculación de parámetros, el SQL solo literal y el subconjunto de consultas admitido.

El build y el Language Server validan el snapshot local sin abrir una conexión a la base. Las llamadas en runtime usan la base SQLite configurada. Los errores recuperables usan `Result`, nunca `throws`.
