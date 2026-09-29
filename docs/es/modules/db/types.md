---
title: Types
description: Tipos públicos exportados por tyrus:db.
---

# Types

Importa desde `tyrus:db` los tipos usados en anotaciones. En particular, importa `Page` explícitamente siempre que una firma de función use el tipo de resultado paginado.

<SignatureBlock>interface Page&lt;T&gt; { readonly items: T[]; readonly total: u64; readonly pageSize: u64; readonly page?: u64; readonly totalPages?: u64; readonly nextCursor?: string; readonly hasMore?: boolean }</SignatureBlock>

En la paginación numerada están presentes `items`, `total`, `pageSize`, `page` y `totalPages`. En la paginación por cursor están presentes `items`, `total`, `pageSize` y `hasMore`; `nextCursor` está presente cuando hay otra página disponible.
