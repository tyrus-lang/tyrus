---
title: Type KeyboardEvent
description: Key identity and control methods for keyboard events.
---

# KeyboardEvent

Received by `onKeyDown`, `onKeyUp`, and `onKeyPress`:

| Field | Type | Description |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | The element the event was dispatched to. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | The element whose handler is running. |
| `key` | `string` | The value of the key, such as `"Enter"` or `"a"`. |
| `code` | `string` | The physical key, such as `"KeyA"`, whatever the keyboard layout. |
| `preventDefault` | `() => void` | Cancels the default browser action. |
| `stopPropagation` | `() => void` | Keeps the event from reaching the elements above. |

<!-- @include: ../../../.fragments/modules/web/types/keyboardevent.md -->
