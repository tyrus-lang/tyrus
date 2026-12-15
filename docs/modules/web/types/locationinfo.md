---
title: Type LocationInfo
description: Current path, query, and fragment returned by `location`.
---

# LocationInfo

Reactive view of the current URL returned by [`location`](../router-primitives.md#location). Reading a member inside JSX or an `effect` subscribes to navigation:

| Field | Type | Description |
|-------|------|-------------|
| `pathname` | `string` | The current route path, without the router base. |
| `search` | `() => string` | The query string, including `?`, or an empty string. |
| `hash` | `() => string` | The fragment, including `#`, or an empty string. |

Import `LocationInfo` by name to read its members, as with any interface of a `tyrus:*` module.

<!-- @include: ../../../.fragments/modules/web/router-primitives/location.md -->
