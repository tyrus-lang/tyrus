---
title: Banco de dados
description: SQL e ORM/ODM para SQLite, PostgreSQL e MySQL com snapshots offline de schema.
---

# tyrus:db

`tyrus:db` fornece operações SQL relacionais para SQLite, PostgreSQL e MySQL com validação offline do schema. Toda operação SQL e ORM/ODM é assíncrona: use `await` e trate o `Promise<Result<..., DbError>>`. Configure `database` em `tyrus.json` e forneça um snapshot local do schema antes de compilar. A introspecção SQLite e os comandos de migration estão em [Comandos de schema do banco](/pt/tooling/cli#comandos-de-schema-do-banco).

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
- [Modelos de banco de dados](./models.md) declaram e validam mapeamentos explícitos de tabelas e colunas relacionais.
- [Migrations](./migrations.md) explica como gerar, revisar e aplicar migrations de schema e seeds.
- [Joins SQL](./joins.md) descrevem joins internos e externos e os campos opcionais exigidos no resultado.
- [Agregações](./aggregates.md) descreve projeções de agregação, tipos de retorno e o comportamento sem correspondências.
- [`ExecResult`](./exec-result.md) informa as linhas afetadas e o ID da última inserção.
- [`DbError`](./errors.md) contém um código de erro estável e uma mensagem legível.
- [Segurança SQL](./security.md) descreve a vinculação de parâmetros, SQL apenas literal e o subconjunto de consultas aceito.

## Banco de dados embutido e backends de servidor

O Tyrus oferece suporte a SQLite, PostgreSQL e MySQL para operações SQL e ORM em runtime pela mesma API de modelos. O MongoDB ainda não tem driver de runtime. O mecanismo SQLite é incluído nas aplicações nativas do Tyrus, então desenvolvedores e usuários da aplicação não precisam instalar o SQLite separadamente nem executar um servidor de banco de dados. A aplicação lê e grava um arquivo SQLite separado; por isso, o diretório precisa permitir gravação e o arquivo deve fazer parte da estratégia de backup da aplicação. [Visão geral do SQLite](https://www.sqlite.org/about.html)

Os servidores PostgreSQL e MySQL permanecem externos à aplicação. Configure `database.backend` como `postgresql` ou `mysql` e defina `database.connectionEnv` com o nome da variável de ambiente que contém a URL de conexão; `urlEnv` não é aceito como alias. Em runtime, o Tyrus lê essa variável do ambiente do processo ou do arquivo configurado por `security.envFile`; a URL não é embutida no programa gerado nem escrita em diagnósticos. O bloco opcional `database.pool` aceita `maxConnections` (1–100), `connectTimeoutMs` e `acquireTimeoutMs` (1–120.000 cada), e `idleTimeoutMs` e `maxLifetimeMs` (1–86.400.000 cada). Os padrões são 10 conexões, 10.000 ms, 5.000 ms, 30.000 ms e 1.800.000 ms, respectivamente. O SQLite rejeita esse bloco, e o MongoDB ainda não o aceita porque o driver não está disponível. As conexões de servidor exigem verificação de certificado TLS e hostname por padrão (`sslmode=verify-full` no PostgreSQL e `ssl-mode=VERIFY_IDENTITY` no MySQL); um modo explicitamente mais fraco é rejeitado com `ERR_DB_TLS_CONFIGURATION`.

PostgreSQL oferece atualmente suporte a booleanos, inteiros com sinal, números de ponto flutuante, texto e bytes. MySQL oferece suporte a `SMALLINT`, `INT`, `BIGINT`, números de ponto flutuante, texto e bytes; colunas de resultado MySQL `TINYINT` e `BOOLEAN` ainda não são suportadas. Includes de relações são exclusivos do SQLite; PostgreSQL e MySQL retornam `ERR_DB_FEATURE_UNSUPPORTED` para eles. Valores sem sinal acima do intervalo de 64 bits com sinal e tipos nativos fora desses mapeamentos retornam um `DbError` recuperável. Introspecção de schema, verificação de divergências e comandos de migration continuam exclusivos do SQLite. O build e o Language Server permanecem offline e usam o snapshot local configurado. Falhas recuperáveis usam `Result`, nunca `throws`.
