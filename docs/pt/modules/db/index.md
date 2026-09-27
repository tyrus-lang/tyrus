---
title: Banco de dados
description: Snapshots de schema SQLite e API tyrus:db.
---

# tyrus:db

`tyrus:db` fornece comandos SQLite com validação offline do schema. Configure `database` em `tyrus.json`, crie o schema do banco e execute `tyrus db introspect` antes de compilar. Consulte [Comandos de schema do banco](/pt/tooling/cli#comandos-de-schema-do-banco).

## API disponível

- [`db.exec`](./exec.md) executa `INSERT`, `UPDATE` ou `DELETE` parametrizado e retorna `Result<ExecResult, DbError>`.
- [`db.getOne<T>`](./get-one.md) executa um `SELECT` validado e retorna `Result<DbOne<T>, DbError>`.
- [`db.getMany<T>`](./get-many.md) executa um `SELECT` validado e decodifica cada linha na interface solicitada, retornando `Result<T[], DbError>`.
- [`DbOne<T>`](./db-one.md) contém uma linha opcional no campo `value`.
- [`ExecResult`](./exec-result.md) informa as linhas afetadas e o ID da última inserção.
- [`DbError`](./errors.md) contém um código de erro estável e uma mensagem legível.
- [Segurança SQL](./security.md) descreve a vinculação de parâmetros, SQL apenas literal e o subconjunto de consultas aceito.

O build e o Language Server validam o snapshot local sem abrir uma conexão com o banco. As chamadas em runtime usam o banco SQLite configurado. Falhas recuperáveis usam `Result`, nunca `throws`.
