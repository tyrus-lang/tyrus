---
title: Type FocusEvent
description: Whether the target has focus, and where the focus came from or went to.
---

# FocusEvent

Received by `onFocus`, `onBlur`, `onFocusIn`, and `onFocusOut`:

| Field | Type | Description |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | The element the event was dispatched to. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | The element whose handler is running. |
| `isFocused` | `boolean` | Whether the target has the focus when the handler runs. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | The element losing the focus, or the one receiving it in `onBlur`. Absent when the focus leaves the page. |
| `preventDefault` | `() => void` | Cancels the default browser action. |
| `stopPropagation` | `() => void` | Keeps the event from reaching the elements above. |

<!-- @include: ../../../.fragments/modules/web/types/focusevent.md -->
