---
title: findMany
description: Consulta registros de modelos con filtros validados y parametrizados.
---

# findMany

Usa `db.findMany<T>(filter)` para buscar registros de una interfaz declarada con `@model`. El método devuelve `Result<T[], DbError>` y aplica los mapeos físicos de tabla y columna de la interfaz.

Los campos de un filtro plano se combinan con `AND`. Un valor escalar significa igualdad, como en `db.findMany<User>({ active: true })`. Para comparar, usa un objeto anidado con uno o más operadores entre `eq`, `ne`, `gt`, `gte`, `lt` y `lte`, por ejemplo `db.findMany<User>({ age: { gte: 18 } })`.

Usa `or` con un array no vacío de objetos de filtro para encontrar cualquier alternativa. Los campos de cada objeto se combinan con `AND`, los objetos se combinan con `OR`, y los campos junto a `or` siguen combinándose con todo el grupo mediante `AND`.

Usa `in` con un array no vacío para buscar cualquiera de los valores indicados y `like` con un patrón de texto para usar la coincidencia `LIKE` de SQLite. Todos los valores siguen siendo parámetros y se validan respecto a la columna del modelo seleccionado.

Este ejemplo supone que el modelo declara los campos `active`, `age` y `role`.

<!-- @include: ../../../.fragments/modules/db/find-many/or-filter.md -->

El compilador comprueba cada campo con el modelo y valida la consulta generada y los tipos de parámetros con el snapshot local del schema SQLite. Los valores se vinculan mediante placeholders; los identificadores de tabla y columna provienen únicamente de la declaración del modelo.

`findOne`, inserciones, actualizaciones, eliminaciones y paginación todavía no están implementados. Usa [`db.query<T>`](./query.md) para lecturas y mutaciones personalizadas mientras esas operaciones del ORM siguen pendientes.
