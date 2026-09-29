---
title: Models
description: Declare os mapeamentos de tabelas e colunas SQLite em interfaces.
---

# Modelos de banco de dados

Marque uma interface com `@model("table_name")` para associá-la a uma tabela SQLite. Exporte o modelo pelo módulo e importe-o onde for necessário; a importação disponibiliza operações como `User.findMany(filter)` no nome do tipo do modelo.

<!-- @include: ../../../.fragments/modules/db/models/example.md -->

`@id` identifica o único campo de chave primária do modelo. `@column("physical_name")` mapeia um campo da interface para uma coluna do banco com outro nome; sem essa anotação, os nomes do campo e da coluna devem coincidir. `@unique` exige uma constraint ou um índice único correspondente a uma única coluna. `@default(value)` exige um literal compatível com o tipo do campo e declara o default da coluna; a coluna SQLite mapeada já deve ter uma expressão default. `@foreignKey("teams", "id")` declara uma referência de uma coluna e deve corresponder a uma constraint de chave estrangeira SQLite. Cada coluna do banco pode ser mapeada para apenas um campo da interface. Os metadados do model podem omitir parênteses quando não recebem um valor, enquanto as validator decorations mantêm os parênteses, como em `@email()`.

Quando há um snapshot local do schema, o compilador verifica se a tabela e as colunas mapeadas existem, se os tipos lógicos e a nulabilidade coincidem, se o campo id corresponde à chave primária de uma coluna, se as declarações unique correspondem às constraints do banco, se os defaults existem e se as declarações de chave estrangeira correspondem à relação no banco. `db.query<User>("SELECT * FROM users", [])` expande as colunas físicas mapeadas com aliases para os nomes dos campos da interface. Em projeções explícitas, use `AS` para corresponder aos campos da interface. Os tipos lógicos aceitos são `boolean`, `bytes`, `f64`, `i64`, `string` e `u64`; campos `f32`, `i32` e `u32` mapeiam para os tipos de banco mais largos correspondentes. Colunas nullable devem usar um tipo opcional, como `string?`.

As operações do modelo geram SQL parametrizado a partir dos metadados declarados. `Model.insertOne(data)` insere um registro. `Model.insertMany(rows)` insere de 1 a 500 registros em uma instrução, exige os mesmos campos na mesma ordem em cada registro e usa o limite conservador de 999 valores vinculados do Tyrus. O limite efetivo de registros é o menor entre 500 e `floor(999 / quantidadeDeCampos)`: um modelo com seis campos inseridos aceita no máximo 166 registros por chamada. Um lote maior é rejeitado antes da execução. `Model.updateMany(filter, changes)` e `Model.deleteMany(filter)` afetam todos os registros correspondentes. Toda atualização e exclusão exige um filtro não vazio, e atualizações não podem alterar o campo `@id`. `Model.updateOne` e `Model.deleteOne` exigem uma condição de igualdade em um campo marcado com `@id` ou `@unique`, para não afetarem vários registros. Cada mutação retorna `Result<ExecResult, DbError>`; violações de constraints do banco permanecem erros recuperáveis.

Todos os valores de mutação são parâmetros vinculados. Os identificadores de campos e tabelas vêm da declaração do modelo, e campos desconhecidos, alterações vazias, lotes vazios, campos inconsistentes entre registros, lotes acima do limite e filtros inseguros de operação única são rejeitados antes da execução.
Use [`Model.findOne(filter)`](./find-one.md) para um único resultado opcional, [`Model.findMany(filter)`](./find-many.md) para uma lista tipada e [`db.query<T>`](./query.md) para consultas personalizadas. A paginação ainda não está implementada.
