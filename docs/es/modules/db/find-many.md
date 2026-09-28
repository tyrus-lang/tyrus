---
title: findMany
description: Consulta registros de modelos con filtros validados y parametrizados.
---

# findMany

Usa `db.findMany<T>(filter)` para buscar registros de una interfaz declarada con `@model`. El método devuelve `Result<T[], DbError>` y aplica los mapeos físicos de tabla y columna de la interfaz.

Los campos de un filtro plano se combinan con `AND`. Un valor escalar significa igualdad, como en `db.findMany<User>({ active: true })`. Para comparar, usa un objeto anidado con uno o más operadores entre `eq`, `ne`, `gt`, `gte`, `lt` y `lte`, por ejemplo `db.findMany<User>({ age: { gte: 18 } })`.

El compilador comprueba cada campo con el modelo y valida la consulta generada y los tipos de parámetros con el snapshot local del schema SQLite. Los valores se vinculan mediante placeholders; los identificadores de tabla y columna provienen únicamente de la declaración del modelo.

`findOne`, inserciones, actualizaciones, eliminaciones, grupos `OR`, `in`, `like` y paginación todavía no están implementados. Usa [`db.query<T>`](./query.md) para lecturas y mutaciones personalizadas mientras esas operaciones del ORM siguen pendientes.
