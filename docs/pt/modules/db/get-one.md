---
title: getOne
description: Lê uma linha do SQLite com uma interface de resultado explícita.
---

# db.getOne

<SignatureBlock>getOne&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;DbOne&lt;T&gt;, DbError&gt;</SignatureBlock>

`db.getOne<T>` recebe um literal de string SQL, um literal de array com as expressões dos parâmetros e o nome explícito de uma interface. Aceita o subconjunto de `SELECT` validado pelo snapshot do schema. Quando uma linha corresponde à consulta, `DbOne.value` contém a linha decodificada. Quando nenhuma linha corresponde, `DbOne.value` fica vazio. Falhas de conexão e decodificação retornam `Err(DbError)`.

```tyrus
import { db } from "tyrus:db";

interface DbExample {
    id: i64;
    label: string;
}

const main = (): void => {
    const id: i64 = 1;
    const result = db.getOne<DbExample>("SELECT id, label FROM db_examples WHERE id = ?", [id]);
    match (result) {
        Ok(row) => { print(row.value?.label ?? "No row"); } // Ada
        Err(error) => { printError(error.code); }
    }
};
```

O compilador valida as colunas selecionadas, aliases, quantidade e tipos dos parâmetros com o snapshot local do schema. Uma consulta sem linhas correspondentes é um resultado bem-sucedido, diferente de um `Err` por falha no banco.
