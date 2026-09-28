---
title: findMany
description: Consulte registros de modelos com filtros verificados e parametrizados.
---

# findMany

Importe uma interface `@model` exportada e chame `Model.findMany(filter)` para buscar seus registros. O método retorna `Result<Model[], DbError>` e aplica os mapeamentos físicos de tabela e coluna do modelo.

Os campos de um filtro plano são combinados com `AND`. Um valor escalar significa igualdade, como em `User.findMany({ active: true })`. Para comparações, use um objeto aninhado com um ou mais operadores entre `eq`, `ne`, `gt`, `gte`, `lt` e `lte`, por exemplo `User.findMany({ age: { gte: 18 } })`.

Use `or` com um array não vazio de objetos de filtro para corresponder a qualquer alternativa. Os campos de cada objeto são combinados com `AND`, os objetos são combinados com `OR`, e os campos ao lado de `or` continuam combinados com o grupo inteiro por `AND`.

Use `in` com um array não vazio para corresponder a qualquer valor listado e `like` com um padrão de string para usar a correspondência `LIKE` do SQLite. Todos os valores continuam sendo parâmetros e são verificados em relação à coluna do modelo selecionado.

Este exemplo pressupõe que o modelo declare os campos `active`, `age` e `role`.

<!-- @include: ../../../.fragments/modules/db/find-many/or-filter.md -->

O compilador verifica cada campo em relação ao modelo e valida a consulta gerada e os tipos dos parâmetros contra o snapshot local do schema SQLite. Os valores são vinculados por placeholders; os identificadores de tabela e coluna vêm apenas da declaração do modelo.

`findOne`, inserções, atualizações, exclusões e paginação ainda não foram implementados. Use [`db.query<T>`](./query.md) para leituras e mutações personalizadas enquanto essas operações do ORM permanecem pendentes.
