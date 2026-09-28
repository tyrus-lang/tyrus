---
title: Banco de dados
description: Snapshots de schema SQLite e API tyrus:db.
---

# tyrus:db

`tyrus:db` fornece comandos SQLite com validação offline do schema. Configure `database` em `tyrus.json`, crie o schema do banco e execute `tyrus db introspect` antes de compilar. Consulte [Comandos de schema do banco](/pt/tooling/cli#comandos-de-schema-do-banco).

## API disponível

- [`db.query<T>`](./query.md) executa um `SELECT` validado e retorna `Result<T[], DbError>`; mutações SQL usam a mesma função e retornam `Result<ExecResult, DbError>`.
- [`db.findMany<T>`](./find-many.md) busca registros de modelos com filtros tipados e parametrizados.
- [Modelos de banco de dados](./models.md) declaram e validam mapeamentos explícitos de tabelas e colunas SQLite.
- [Joins SQL](./joins.md) descrevem joins internos e externos e os campos opcionais exigidos no resultado.
- [`COUNT`, `SUM`, `AVG`, `MIN`, `MAX`](./aggregates.md) descrevem projeções de agregação, tipos de retorno e o comportamento sem correspondências.
- [`DbOne<T>`](./db-one.md) é o wrapper de linha opcional reservado para operações ORM de resultado único.
- [`ExecResult`](./exec-result.md) informa as linhas afetadas e o ID da última inserção.
- [`DbError`](./errors.md) contém um código de erro estável e uma mensagem legível.
- [Segurança SQL](./security.md) descreve a vinculação de parâmetros, SQL apenas literal e o subconjunto de consultas aceito.

O build e o Language Server validam o snapshot local sem abrir uma conexão com o banco. As chamadas em runtime usam o banco SQLite configurado. Falhas recuperáveis usam `Result`, nunca `throws`.
