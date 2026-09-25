---
title: Banco de dados
description: Snapshots de schema SQLite e contrato de erro de banco do tyrus:db.
---

# tyrus:db

`tyrus:db` é o módulo nativo de banco de dados. Seu contrato para erros recuperáveis é `DbError`, com um `code` estável e um `message` legível; falhas de banco usam `Result` e não usam `throws`.

As ferramentas de schema SQLite estão disponíveis pela CLI. Consulte [Comandos de schema do banco](/pt/tooling/cli#comandos-de-schema-do-banco) para ver a configuração do projeto, `tyrus db introspect` e `tyrus db check`.

## DbError

`DbError` expõe os campos `code` estável e `message` legível para falhas recuperáveis de banco. A API de SQL tipado está sendo implementada em etapas. Builds e o Language Server usam snapshots locais de schema e não se conectam ao banco.
