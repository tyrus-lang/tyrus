---
title: DbError
description: Consulte erros recuperáveis das operações de tyrus:db.
---

# DbError

`DbError` é o tipo estruturado de erro para falhas recuperáveis de banco de dados.

<SignatureBlock>interface DbError { readonly code: string; readonly message: string }</SignatureBlock>

## Campos

| Campo | Tipo | Finalidade |
| --- | --- | --- |
| `code` | `string` | Identificador estável para tratamento programático, como `ERR_DB_QUERY_FAILED`. |
| `message` | `string` | Explicação legível da falha. |

Operações de banco retornam `Promise<Result<T, DbError>>`. Aguarde cada chamada para receber o `Result` e então trate falhas com `onfail`, `?` ou pattern matching. A API `tyrus:db` não usa `throws`.

## Códigos em runtime

| Código | Significado |
| --- | --- |
| `ERR_DB_CONNECTION_FAILED` | O banco SQLite configurado não pôde ser aberto. |
| `ERR_DB_SQLITE_BUSY` | SQLite não obteve o bloqueio necessário antes do timeout. |
| `ERR_DB_SQLITE_CONSTRAINT` | Uma restrição do banco recusou a alteração. |
| `ERR_DB_EXECUTE_FAILED` | SQLite recusou ou não conseguiu executar o comando. |
| `ERR_DB_INVALID_PARAMETERS` | Os parâmetros não puderam ser codificados como valores suportados. |
| `ERR_DB_VALUE_OUT_OF_RANGE` | Um valor não pôde ser representado pelo tipo SQLite de destino. |
