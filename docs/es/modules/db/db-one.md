---
title: DbOne
description: La fila opcional que devuelve db.getOne.
---

# DbOne&lt;T&gt;

<SignatureBlock>type DbOne&lt;T&gt; = { value: T? }</SignatureBlock>

`DbOne<T>` es el valor exitoso que devuelve [`db.getOne<T>`](./get-one.md). Su campo `value` contiene la fila decodificada cuando la consulta encuentra una y queda vacío cuando no encuentra ninguna. La consulta sigue devolviendo `Result<DbOne<T>, DbError>`, por lo que los fallos de la base permanecen separados de la ausencia de una fila.

La mayoría del código puede inferir este tipo a partir de `db.getOne<T>`. Cuando se necesite una anotación explícita, importa `DbOne` de `tyrus:db` en la misma declaración de importación que los demás tipos.
