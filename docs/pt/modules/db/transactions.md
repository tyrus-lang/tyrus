---
title: Transações
description: Handles explícitos de transação SQL para agrupar operações db.query.
---

# Transações de banco de dados

Use `db.beginTransaction()` para iniciar uma transação, passe o handle como `{ transaction }` no terceiro argumento de `db.query` e finalize com `db.commitTransaction(transaction)` ou `db.rollbackTransaction(transaction)`. Cada chamada é assíncrona e retorna `Promise<Result<T, DbError>>`; trate cada resultado com `onfail`, `?` ou pattern matching.

`db.beginTransaction()` retorna `Promise<Result<DbTransaction, DbError>>`; commit e rollback retornam `Promise<Result<void, DbError>>`. Importe `DbTransaction` de `tyrus:db` somente ao escrevê-lo em uma anotação de tipo explícita; handles inferidos não precisam de um import separado.

## Escopo

O handle da transação mantém as consultas SQL na mesma conexão e transação para SQLite, PostgreSQL ou MySQL. O contexto público de transação atual se aplica a `db.query`; métodos de Model ainda não o aceitam. Transações MongoDB não estão disponíveis nesta API.

As transações são explícitas: uma sequência bem-sucedida deve executar commit, enquanto uma sequência com falha deve executar rollback antes de retornar o erro. Se uma transação for abandonada sem nenhuma dessas operações, o runtime executa rollback quando o serviço de banco de dados é encerrado; não use isso como fluxo normal.

O handle é opaco e deve ser passado de volta sem alterações. Ele não é um ID de linha nem um token de segurança, e aplicações não devem expô-lo a clientes.
