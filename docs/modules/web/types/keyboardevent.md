---
title: Type KeyboardEvent
description: Key identity and control methods for keyboard events.
---

# KeyboardEvent

Synthetic keyboard event passed to `onKeyDown`, `onKeyUp`, and `onKeyPress`:

| Field | Type | Description |
|-------|------|-------------|
| `target` | `EventTarget` | The DOM element receiving keyboard focus. |
| `key` | `string` | The value of the key pressed (such as `"Enter"`, `"Escape"`). |
| `code` | `string` | Physical key code identifier. |
| `preventDefault` | `(() => void)?` | Cancels default browser action when provided. |
| `stopPropagation` | `(() => void)?` | Prevents bubbling of the event up the DOM tree. |




<!-- @include: ../../../.fragments/modules/web/types/keyboardevent.md -->
