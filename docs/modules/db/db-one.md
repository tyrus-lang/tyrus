---
title: DbOne
description: Wrapper for an optional single ORM result.
---

# DbOne&lt;T&gt;

<SignatureBlock>type DbOne&lt;T&gt; = { value: T? }</SignatureBlock>

`DbOne<T>` is the successful value reserved for a future ORM `findOne<T>` operation. Its `value` field will contain the decoded row when a match exists and remain empty when there is no match. Raw SQL `db.query<T>` returns an array for `SELECT` statements.

The current raw SQL API does not return `DbOne<T>`. When ORM single-result operations are implemented, most code will infer this wrapper; import `DbOne` from `tyrus:db` only when an explicit annotation is needed.
