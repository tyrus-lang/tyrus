---
title: query
description: Executa consultas tipadas e mutações SQLite parametrizadas.
---

# db.query

<SignatureBlock>query&lt;T&gt;(sql: string, parameters: unknown[]): Result&lt;T[], DbError&gt;</SignatureBlock>

<SignatureBlock>query(sql: string, parameters: unknown[]): Result&lt;ExecResult, DbError&gt;</SignatureBlock>

`db.query<T>` executa um `SELECT` validado e decodifica cada linha retornada na interface `T`, que deve ser citada explicitamente. Uma consulta sem linhas correspondentes retorna um array vazio. Para `INSERT`, `UPDATE` e `DELETE`, chame `db.query` sem argumento de tipo; o retorno é `ExecResult`, com a quantidade de linhas afetadas e o ID da última inserção.

`COUNT`, `SUM`, `AVG`, `MIN` e `MAX` são aceitos em `SELECT`. Consulte [Agregações SQL](./aggregates.md) para tipos de resultado, aliases, exemplos e o comportamento sem correspondências.

Dentro de uma string de `db.query`, o Language Server completa expressões de agregação, cláusulas SQL, tabelas e colunas do snapshot local do schema. Passe o cursor sobre uma tabela ou coluna para ver o schema, ou sobre o nome de uma agregação para ver sua assinatura e o comportamento do resultado.

Para inspecionar uma consulta no editor, posicione o cursor dentro da string SQL, abra as Ações de Código e escolha **Explain SQL query**. O resultado inclui o SQL normalizado, os tipos dos parâmetros com os valores ocultos e os campos retornados; a validação usa o snapshot local sem abrir conexão com o banco. A explicação no editor aceita strings SQL de até 64 KiB.

Joins internos e externos exigem que os campos de resultado reflitam o lado que pode estar ausente. Consulte [Joins SQL](./joins.md).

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
