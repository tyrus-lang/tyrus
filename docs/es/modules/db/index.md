---
title: Base de datos
description: Snapshots de schema SQLite y API tyrus:db.
---

# tyrus:db

`tyrus:db` ofrece comandos SQLite con validación offline del schema. Configura `database` en `tyrus.json`, crea el schema de la base y ejecuta `tyrus db introspect` antes de compilar. Consulta [Comandos de schema de la base](/es/tooling/cli#comandos-del-schema-de-la-base).

## API disponible

- [`db.exec`](./exec.md) ejecuta `INSERT`, `UPDATE` o `DELETE` parametrizado y devuelve `Result<ExecResult, DbError>`.
- [`db.getOne<T>`](./get-one.md) ejecuta un `SELECT` validado y devuelve `Result<DbOne<T>, DbError>`.
- [`db.getMany<T>`](./get-many.md) ejecuta un `SELECT` validado y decodifica cada fila en la interfaz solicitada, devolviendo `Result<T[], DbError>`.
- [`DbOne<T>`](./db-one.md) contiene una fila opcional en el campo `value`.
- [`ExecResult`](./exec-result.md) informa las filas afectadas y el ID de la última inserción.
- [`DbError`](./errors.md) contiene un código de error estable y un mensaje legible.
- [Seguridad SQL](./security.md) describe la vinculación de parámetros, el SQL solo literal y el subconjunto de consultas admitido.

El build y el Language Server validan el snapshot local sin abrir una conexión a la base. Las llamadas en runtime usan la base SQLite configurada. Los errores recuperables usan `Result`, nunca `throws`.
