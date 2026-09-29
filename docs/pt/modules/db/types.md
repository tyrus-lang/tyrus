---
title: Types
description: Tipos públicos exportados por tyrus:db.
---

# Types

Importe de `tyrus:db` os tipos usados em anotações. Em especial, importe `Page` explicitamente sempre que uma assinatura de função usar o tipo de resultado paginado.

<SignatureBlock>interface Page&lt;T&gt; { readonly items: T[]; readonly total: u64; readonly pageSize: u64; readonly page?: u64; readonly totalPages?: u64; readonly nextCursor?: string; readonly hasMore?: boolean }</SignatureBlock>

Na paginação numerada, `items`, `total`, `pageSize`, `page` e `totalPages` estão presentes. Na paginação por cursor, `items`, `total`, `pageSize` e `hasMore` estão presentes; `nextCursor` está presente quando há outra página disponível.
