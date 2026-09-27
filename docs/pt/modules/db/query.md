---
title: query
description: Executa consultas tipadas e mutações SQLite parametrizadas.
---

# db.query

<SignatureBlock>query&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;T[], DbError&gt;</SignatureBlock>

<SignatureBlock>query(sql: string, parameters: unknown[]): Result&lt;ExecResult, DbError&gt;</SignatureBlock>

`db.query<T>` executa um `SELECT` validado e decodifica cada linha retornada na interface `T`, que deve ser citada explicitamente. Uma consulta sem linhas correspondentes retorna um array vazio. Para `INSERT`, `UPDATE` e `DELETE`, chame `db.query` sem argumento de tipo; o retorno é `ExecResult`, com a quantidade de linhas afetadas e o ID da última inserção.

`COUNT(*)` e `COUNT(column)` retornam `i64`. `SUM(column)` aceita `i64` ou `f64` e retorna o tipo opcional correspondente. `AVG(column)` aceita `i64` ou `f64` e retorna `f64?`. `MIN(column)` e `MAX(column)` aceitam `i64`, `f64` ou `string` e retornam o tipo opcional correspondente. Toda agregação exige alias explícito com `AS`, como em `COUNT(*) AS total`. Múltiplas projeções de agregação são aceitas, mas agregações e colunas comuns não podem ser misturadas porque `GROUP BY` ainda não é aceito. Exceto `COUNT`, uma agregação retorna um opcional vazio quando nenhum valor corresponde à consulta.

```tyrus
import { db } from "tyrus:db";

interface DbExample {
    id: i64;
    label: string;
}

const main = (): void => {
    const id: i64 = 1;
    const updated = db.query("UPDATE db_examples SET label = ? WHERE id = ?", ["Ada", id]);
    match (updated) {
        Ok(result) => { print(result.rowsAffected); } // 1
        Err(error) => { printError(error.code); }
    }
    const selected = db.query<DbExample>("SELECT * FROM db_examples WHERE id = ?", [id]);
    match (selected) {
        Ok(rows) => { print(rows.length); } // 1
        Err(error) => { printError(error.code); }
    }
};
```

O compilador valida o tipo da instrução, as colunas selecionadas, os aliases, a quantidade e os tipos dos parâmetros com o snapshot local do schema. O SQL deve ser um literal de string e os valores devem ser enviados em um literal de array separado. Consulte [Segurança SQL](./security.md) para o subconjunto de instruções aceito e as regras de vinculação.
