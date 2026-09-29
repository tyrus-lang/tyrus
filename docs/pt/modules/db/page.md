---
title: Page
description: Tipo de paginação exportado por tyrus:db.
---

# Page

Importe de `tyrus:db` os tipos usados em anotações. Em especial, importe `Page` explicitamente sempre que uma assinatura de função usar o tipo de resultado paginado.

<SignatureBlock>interface Page&lt;T&gt; { readonly items: T[]; readonly total: u64; readonly pageSize: u64; readonly page?: u64; readonly totalPages?: u64; readonly nextCursor?: string; readonly hasMore?: boolean }</SignatureBlock>

A paginação numerada retorna `items`, `total`, `pageSize`, `page` e `totalPages`. A paginação por cursor retorna `items`, `total`, `pageSize` e `hasMore`, além de `nextCursor` quando existe outra página. Os campos do modo de paginação inativo são omitidos.
