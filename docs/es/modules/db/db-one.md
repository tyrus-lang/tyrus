---
title: DbOne
description: Wrapper para un resultado ORM opcional.
---

# DbOne&lt;T&gt;

<SignatureBlock>type DbOne&lt;T&gt; = { value: T? }</SignatureBlock>

`DbOne<T>` es el valor exitoso reservado para una futura operación ORM `findOne<T>`. Su campo `value` contendrá la fila decodificada cuando haya una coincidencia y quedará vacío cuando no la haya. El SQL puro `db.query<T>` devuelve un array para las instrucciones `SELECT`.

La API actual de SQL puro no devuelve `DbOne<T>`. Cuando se implementen las operaciones ORM de resultado único, la mayoría del código podrá inferir este wrapper; importa `DbOne` de `tyrus:db` solo cuando se necesite una anotación explícita.
