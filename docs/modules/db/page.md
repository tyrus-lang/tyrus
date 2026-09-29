---
title: Page
description: Pagination result type exported by tyrus:db.
---

# Page

Import the types used in annotations from `tyrus:db`. In particular, import `Page` explicitly whenever a function signature uses the paginated result type.

<SignatureBlock>interface Page&lt;T&gt; { readonly items: T[]; readonly total: u64; readonly pageSize: u64; readonly page?: u64; readonly totalPages?: u64; readonly nextCursor?: string; readonly hasMore?: boolean }</SignatureBlock>

Numbered pagination returns `items`, `total`, `pageSize`, `page`, and `totalPages`. Cursor pagination returns `items`, `total`, `pageSize`, and `hasMore`, plus `nextCursor` when another page is available. Fields for the inactive pagination mode are omitted.
