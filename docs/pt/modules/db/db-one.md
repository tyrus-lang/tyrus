---
title: DbOne
description: A linha opcional retornada por db.getOne.
---

# DbOne&lt;T&gt;

<SignatureBlock>type DbOne&lt;T&gt; = { value: T? }</SignatureBlock>

`DbOne<T>` é o valor de sucesso retornado por [`db.getOne<T>`](./get-one.md). Seu campo `value` contém a linha decodificada quando a consulta encontra uma linha e fica vazio quando não encontra nenhuma. A consulta ainda retorna `Result<DbOne<T>, DbError>`, mantendo falhas no banco separadas da ausência de uma linha.

A maioria dos códigos pode inferir esse tipo a partir de `db.getOne<T>`. Quando uma anotação explícita for necessária, importe `DbOne` de `tyrus:db` na mesma declaração de import dos outros tipos.
