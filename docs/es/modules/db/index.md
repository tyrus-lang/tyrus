---
title: Base de datos
description: Snapshots de schema SQLite y superficie actual de la API tyrus:db.
---

# tyrus:db

`tyrus:db` es el módulo nativo de base de datos. Las herramientas de schema SQLite están disponibles desde la CLI. Consulta [Comandos de schema de la base](/es/tooling/cli#comandos-del-schema-de-la-base) para ver la configuración del proyecto, `tyrus db introspect` y `tyrus db check`.

## Estado de la API

El contrato para errores recuperables es [`DbError`](./errors.md), con `code` estable y `message` legible. Los fallos de base usan `Result` y no usan `throws`. La API de SQL tipado se está implementando por etapas. Los builds y el Language Server usan snapshots locales de schema y no se conectan a la base.
