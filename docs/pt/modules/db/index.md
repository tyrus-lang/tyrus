---
title: Banco de dados
description: Snapshots de schema SQLite e superfície atual da API tyrus:db.
---

# tyrus:db

`tyrus:db` é o módulo nativo de banco de dados. As ferramentas de schema SQLite estão disponíveis pela CLI. Consulte [Comandos de schema do banco](/pt/tooling/cli#comandos-de-schema-do-banco) para ver a configuração do projeto, `tyrus db introspect` e `tyrus db check`.

## Status da API

O contrato para erros recuperáveis é [`DbError`](./errors.md), com `code` estável e `message` legível. Falhas de banco usam `Result` e não usam `throws`. A API de SQL tipado está sendo implementada em etapas. Builds e o Language Server usam snapshots locais de schema e não se conectam ao banco.
