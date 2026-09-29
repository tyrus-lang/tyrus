---
title: Page
description: Tipo de paginación exportado por tyrus:db.
---

# Page

Importa desde `tyrus:db` los tipos usados en anotaciones. En particular, importa `Page` explícitamente siempre que una firma de función use el tipo de resultado paginado.

<SignatureBlock>interface Page&lt;T&gt; { readonly items: T[]; readonly total: u64; readonly pageSize: u64; readonly page?: u64; readonly totalPages?: u64; readonly nextCursor?: string; readonly hasMore?: boolean }</SignatureBlock>

La paginación numerada devuelve `items`, `total`, `pageSize`, `page` y `totalPages`. La paginación por cursor devuelve `items`, `total`, `pageSize` y `hasMore`, además de `nextCursor` cuando hay otra página. Se omiten los campos del modo de paginación inactivo.
