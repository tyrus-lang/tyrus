---
title: Models
description: Declare os mapeamentos de tabelas e colunas SQLite em interfaces.
---

# Modelos de banco de dados

Marque uma interface com `@model("table_name")` para associá-la a uma tabela SQLite. Exporte o modelo pelo módulo e importe-o onde for necessário; a importação disponibiliza operações como `User.findMany(filter)` no nome do tipo do modelo.

<!-- @include: ../../../.fragments/modules/db/models/example.md -->

`@id` identifica o único campo de chave primária do modelo. `@column("physical_name")` mapeia um campo da interface para uma coluna do banco com outro nome; sem essa anotação, os nomes do campo e da coluna devem coincidir. `@unique` exige uma constraint ou um índice único correspondente a uma única coluna. `@default` indica que a coluna no banco possui uma expressão default. `@foreignKey("teams", "id")` declara uma referência de uma coluna e deve corresponder a uma constraint de chave estrangeira SQLite. Cada coluna do banco pode ser mapeada para apenas um campo da interface.

Quando há um snapshot local do schema, o compilador verifica se a tabela e as colunas mapeadas existem, se os tipos lógicos e a nulabilidade coincidem, se o campo id corresponde à chave primária de uma coluna, se as declarações unique correspondem às constraints do banco, se os defaults existem e se as declarações de chave estrangeira correspondem à relação no banco. `db.query<User>("SELECT * FROM users", [])` expande as colunas físicas mapeadas com aliases para os nomes dos campos da interface. Em projeções explícitas, use `AS` para corresponder aos campos da interface. Os tipos lógicos aceitos são `boolean`, `bytes`, `f64`, `i64`, `string` e `u64`; campos `f32`, `i32` e `u32` mapeiam para os tipos de banco mais largos correspondentes. Colunas nullable devem usar um tipo opcional, como `string?`.

O carregamento de relações, leituras de um único registro e mutações por modelo ainda não foram implementados. Use [`Model.findMany(filter)`](./find-many.md) para filtros tipados de modelo e [`db.query<T>`](./query.md) para leituras personalizadas e mutações parametrizadas.
