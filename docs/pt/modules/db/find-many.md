---
title: findMany
description: Consulte registros de modelos com filtros verificados e parametrizados.
---

# findMany

Use `db.findMany<T>(filter)` para buscar registros de uma interface declarada com `@model`. O método retorna `Result<T[], DbError>` e aplica os mapeamentos físicos de tabela e coluna da interface.

Os campos de um filtro plano são combinados com `AND`. Um valor escalar significa igualdade, como em `db.findMany<User>({ active: true })`. Para comparações, use um objeto aninhado com um ou mais operadores entre `eq`, `ne`, `gt`, `gte`, `lt` e `lte`, por exemplo `db.findMany<User>({ age: { gte: 18 } })`.

O compilador verifica cada campo em relação ao modelo e valida a consulta gerada e os tipos dos parâmetros contra o snapshot local do schema SQLite. Os valores são vinculados por placeholders; os identificadores de tabela e coluna vêm apenas da declaração do modelo.

`findOne`, inserções, atualizações, exclusões, grupos `OR`, `in`, `like` e paginação ainda não foram implementados. Use [`db.query<T>`](./query.md) para leituras e mutações personalizadas enquanto essas operações do ORM permanecem pendentes.
