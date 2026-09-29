---
title: Types
description: Public types exported by tyrus:db.
---

# Types

Import the types used in annotations from `tyrus:db`. In particular, import `Page` explicitly whenever a function signature uses the paginated result type.

<SignatureBlock>interface Page&lt;T&gt; { readonly items: T[]; readonly total: u64; readonly pageSize: u64; readonly page?: u64; readonly totalPages?: u64; readonly nextCursor?: string; readonly hasMore?: boolean }</SignatureBlock>

For numbered pagination, `items`, `total`, `pageSize`, `page` and `totalPages` are present. For cursor pagination, `items`, `total`, `pageSize` and `hasMore` are present; `nextCursor` is present when another page is available.
