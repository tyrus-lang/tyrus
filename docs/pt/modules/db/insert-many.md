---
title: insertMany
description: Insere atomicamente um lote limitado de registros do modelo.
---

# Model.insertMany

Chame `User.insertMany(rows)` em um modelo importado para inserir vários registros em uma única instrução SQL. Todas as linhas devem informar os mesmos campos na mesma ordem. Os valores são vinculados como parâmetros, e uma falha de constraint rejeita a instrução com um `DbError` recuperável.

O tipo de retorno é `Promise<Result<ExecResult, DbError>>`; aguarde a chamada antes de usar o `Result`. O lote deve conter de 1 a 500 linhas e não pode exceder o limite conservador de 999 parâmetros vinculados do Tyrus. O limite efetivo de linhas é `min(500, floor(999 / quantidadeDeCampos))`; por exemplo, linhas com seis campos informados permitem no máximo 166 registros por chamada.

Colunas obrigatórias, não nullable e sem default no banco precisam ser informadas em todas as linhas. Colunas nullable, colunas com default no snapshot local do banco e a única chave primária `@id` do modelo podem ser omitidas. Uma chave primária omitida só é gerada quando o schema da tabela configurada define uma identidade ou um default para ela.

Este fragmento pressupõe um modelo `User` importado com um campo `email`.

<!-- @include: ../../../.fragments/modules/db/insert-many/example.md -->

Use [`Model.insertOne(data)`](./insert-one.md) para inserir um único registro.
