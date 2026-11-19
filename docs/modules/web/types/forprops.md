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

When `keyBy` is omitted, `<For>` uses the item position as its key. Provide `keyBy` for object lists that can be reordered or filtered. Keys must be unique and present on every item; invalid or duplicate keys are reported to the console and the previous rendered list remains in place. Reused item slots move with their keys. When a keyed row keeps the same function component root, replacing its item updates props, including `index`, while preserving its owner and local signals. Nested function components at the same traversal position and with the same function also preserve their owners and local signals; a changed function or position disposes the old instance. Calls to `signal()` must keep the same order in each retained component. Compatible HTML nodes are reconciled recursively; nodes with refs, bindings, or reactive props are replaced so their effects remain attached to the correct nodes. Changing the root shape disposes the previous item scope.



<!-- @include: ../../../.fragments/modules/web/types/for.md -->
