---
title: getMany
description: Lê e decodifica várias linhas do SQLite.
---

# db.getMany

<SignatureBlock>getMany&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;T[], DbError&gt;</SignatureBlock>

`db.getMany<T>` recebe um literal de string SQL, um literal de array com as expressões dos parâmetros e o nome explícito de uma interface. Aceita o subconjunto de `SELECT` validado pelo snapshot do schema. Cada linha retornada é decodificada associando os nomes das colunas do resultado aos campos da interface. Uma consulta sem linhas correspondentes retorna um array vazio.

```tyrus
import { db } from "tyrus:db";

interface DbExample {
    id: i64;
    label: string;
}

const main = (): void => {
    const minimumId: i64 = 1;
    const result = db.getMany<DbExample>("SELECT * FROM db_examples WHERE id >= ? ORDER BY id", [minimumId]);
    match (result) {
        Ok(rows) => { print(rows.length); } // 1
        Err(error) => { printError(error.code); }
    }
};
```

O compilador valida as colunas selecionadas, aliases, quantidade e tipos dos parâmetros com o snapshot local do schema. Para `SELECT *`, a geração de código seleciona apenas os campos declarados por `T`. Falhas de conexão ou de decodificação das linhas retornam `Err(DbError)`. Consulte [Segurança SQL](./security.md) para conhecer a vinculação de parâmetros e as restrições de consulta.
