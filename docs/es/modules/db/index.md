---
title: Base de datos
description: Snapshots de schema SQLite y superficie actual de la API tyrus:db.
---

# tyrus:db

`tyrus:db` es el módulo nativo de base de datos. Las herramientas de schema SQLite están disponibles desde la CLI. Consulta [Comandos de schema de la base](/es/tooling/cli#comandos-del-schema-de-la-base) para ver la configuración del proyecto, `tyrus db introspect` y `tyrus db check`.

## Estado de la API

La única exportación del lenguaje disponible actualmente es el tipo [`DbError`](./errors.md), con `code` estable y `message` legible. Todavía no hay funciones de consulta de base de datos que puedan llamar los programas tyrus. Las funciones previstas `db.getOne<T>`, `db.getMany<T>` y `db.exec` se están implementando por etapas y devolverán `Result<T, DbError>`; no usarán `throws`. Hoy, las operaciones de base de datos disponibles para el desarrollador son los comandos `tyrus db introspect` y `tyrus db check` de la CLI. Los builds y el Language Server usan snapshots locales de schema y no se conectan a la base.
