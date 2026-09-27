---
title: DbOne
description: Wrapper para um resultado ORM opcional.
---

# DbOne&lt;T&gt;

<SignatureBlock>type DbOne&lt;T&gt; = { value: T? }</SignatureBlock>

`DbOne<T>` é o valor de sucesso reservado para uma futura operação ORM `findOne<T>`. Seu campo `value` conterá a linha decodificada quando houver correspondência e ficará vazio quando não houver. O SQL puro `db.query<T>` retorna um array para instruções `SELECT`.

A API atual de SQL puro não retorna `DbOne<T>`. Quando as operações ORM de resultado único forem implementadas, a maioria dos códigos poderá inferir esse wrapper; importe `DbOne` de `tyrus:db` apenas quando uma anotação explícita for necessária.
