---
title: Banco de dados
description: Snapshots de schema SQLite e API tyrus:db.
---

# tyrus:db

`tyrus:db` fornece comandos SQLite com validação offline do schema. Toda operação SQL e ORM/ODM é assíncrona: use `await` e trate o `Promise<Result<..., DbError>>`. Configure `database` em `tyrus.json`, crie o schema do banco e execute `tyrus db introspect` antes de compilar. Consulte [Comandos de schema do banco](/pt/tooling/cli#comandos-de-schema-do-banco).

## API disponível

- [`db.query<T>`](./query.md) executa um `SELECT` validado e retorna `Promise<Result<T[], DbError>>`; mutações SQL usam a mesma função e retornam `Promise<Result<ExecResult, DbError>>`.
- [`Model.findMany(filter)`](./find-many.md)
- [`Model.findOne(filter)`](./find-one.md) retorna um registro correspondente ou um valor de ausência tipado usando um filtro tipado e parametrizado.
- [`Model.insertOne(data)`](./insert-one.md) insere um registro do modelo e retorna `Promise<Result<ExecResult, DbError>>`.
- [`Model.insertMany(rows)`](./insert-many.md) insere um lote limitado de registros do modelo e retorna `Promise<Result<ExecResult, DbError>>`.
- [`Model.updateOne(filter, changes)`](./update-one.md) atualiza um registro identificado por um campo único.
- [`Model.updateMany(filter, changes)`](./update-many.md) atualiza todos os registros que correspondem a um filtro não vazio.
- [`Model.deleteOne(filter)`](./delete-one.md) exclui um registro identificado por um campo único.
- [`Model.deleteMany(filter)`](./delete-many.md) exclui todos os registros que correspondem a um filtro não vazio.
- [`Model.count(filter)`](./count.md) retorna a quantidade de registros correspondentes como `Promise<Result<u64, DbError>>` e aceita `{}` para contar todos os registros.
- [`Page<T>`](./page.md) documenta o tipo de retorno da paginação, que deve ser importado explicitamente.
- [Modelos de banco de dados](./models.md) declaram e validam mapeamentos explícitos de tabelas e colunas SQLite.
- [Migrations](./migrations.md) explica como gerar, revisar e aplicar migrations de schema e seeds.
- [Joins SQL](./joins.md) descrevem joins internos e externos e os campos opcionais exigidos no resultado.
- [Agregações](./aggregates.md) descreve projeções de agregação, tipos de retorno e o comportamento sem correspondências.
- [`ExecResult`](./exec-result.md) informa as linhas afetadas e o ID da última inserção.
- [`DbError`](./errors.md) contém um código de erro estável e uma mensagem legível.
- [Segurança SQL](./security.md) descreve a vinculação de parâmetros, SQL apenas literal e o subconjunto de consultas aceito.

## Banco de dados embutido e backends de servidor

Atualmente, o Tyrus oferece suporte apenas ao SQLite. O mecanismo SQLite é incluído nas aplicações nativas do Tyrus, então desenvolvedores e usuários da aplicação não precisam instalar o SQLite separadamente nem executar um servidor de banco de dados. A aplicação lê e grava um arquivo SQLite separado; por isso, o diretório precisa permitir gravação e o arquivo deve fazer parte da estratégia de backup da aplicação. O SQLite foi projetado como um mecanismo de banco de dados pequeno, em processo e sem servidor. [Visão geral do SQLite](https://www.sqlite.org/about.html)

MySQL, PostgreSQL e MongoDB ainda não estão disponíveis como backends. O projeto previsto é incluir os drivers de conexão e a integração ORM/ODM no runtime do Tyrus, mantendo cada servidor de banco de dados externo à aplicação. O desenvolvedor fica responsável por provisionar e operar o servidor, localmente ou por meio de um serviço gerenciado, e configurar a aplicação Tyrus publicada para acessá-lo. Quem usa a aplicação não instala nem configura um servidor de banco de dados.

O build e o Language Server validam o snapshot local sem abrir uma conexão com o banco. As chamadas em runtime usam o banco SQLite configurado. Falhas recuperáveis usam `Result`, nunca `throws`.
