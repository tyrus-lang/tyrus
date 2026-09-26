---
title: DbOne
description: The optional row returned by db.getOne.
---

# DbOne&lt;T&gt;

<SignatureBlock>type DbOne&lt;T&gt; = { value: T? }</SignatureBlock>

`DbOne<T>` is the successful value returned by [`db.getOne<T>`](./get-one.md). Its `value` field contains the decoded row when the query finds one, and is empty when the query finds no rows. The query itself still returns `Result<DbOne<T>, DbError>`, so database failures remain separate from an absent row.

Most code can infer this type from `db.getOne<T>`. When an explicit annotation is needed, import `DbOne` from `tyrus:db` in the same named import as the other types.
