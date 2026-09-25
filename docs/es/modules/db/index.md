---
title: Base de datos
description: Snapshots de schema SQLite y contrato de errores de base de tyrus:db.
---

# tyrus:db

`tyrus:db` es el módulo nativo de base de datos. Su contrato para errores recuperables es `DbError`, con un `code` estable y un `message` legible; los fallos de base usan `Result` y no usan `throws`.

Las herramientas de schema SQLite están disponibles desde la CLI. Consulta [Comandos de schema de la base](/es/tooling/cli#comandos-del-schema-de-la-base) para ver la configuración del proyecto, `tyrus db introspect` y `tyrus db check`.

## DbError

`DbError` expone los campos `code` estable y `message` legible para fallos recuperables de la base. La API de SQL tipado se está implementando por etapas. Los builds y el Language Server usan snapshots locales de schema y no se conectan a la base.
