---
title: Type ForProps
description: Items and fallback content for `<For>`.
---

# ForProps

Properties accepted by the fine-grained list rendering component `<For>`:

| Field | Type | Description |
|-------|------|-------------|
| `each` | `unknown` | An array or reactive accessor returning an array of items to iterate over. |
| `fallback` | `unknown?` | Optional node or component rendered when the collection is empty. |
| `keyBy` | `string?` | Own item property containing a unique string or finite numeric key. |

When `keyBy` is omitted, `<For>` uses the item position as its key. Provide `keyBy` for object lists that can be reordered or filtered. Keys must be unique and present on every item; invalid or duplicate keys are reported to the console and the previous rendered list remains in place. Reused item slots move with their keys. When a keyed row's root is the same function component and its child list is unchanged, reordering or replacing its item updates props, including `index`, while preserving its owner, local signals, and DOM nodes. Other root shapes are rerendered and their old scope is disposed; recursive VNode reconciliation for every shape remains pending.



<!-- @include: ../../../.fragments/modules/web/types/for.md -->
