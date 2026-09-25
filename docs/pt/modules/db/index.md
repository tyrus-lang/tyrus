---
title: Banco de dados
description: Snapshots de schema SQLite e superfície atual da API tyrus:db.
---

# tyrus:db

`tyrus:db` é o módulo nativo de banco de dados. As ferramentas de schema SQLite estão disponíveis pela CLI. Consulte [Comandos de schema do banco](/pt/tooling/cli#comandos-de-schema-do-banco) para ver a configuração do projeto, `tyrus db introspect` e `tyrus db check`.

## Status da API

A única exportação da linguagem disponível atualmente é o tipo [`DbError`](./errors.md), com `code` estável e `message` legível. Ainda não há funções de consulta de banco que possam ser chamadas por programas tyrus. As funções planejadas `db.getOne<T>`, `db.getMany<T>` e `db.exec` estão sendo implementadas em etapas e retornarão `Result<T, DbError>`; elas não usarão `throws`. Hoje, as operações de banco disponíveis ao desenvolvedor são os comandos `tyrus db introspect` e `tyrus db check` da CLI. Builds e o Language Server usam snapshots locais de schema e não se conectam ao banco.
