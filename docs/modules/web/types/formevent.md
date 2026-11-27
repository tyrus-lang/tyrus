---
title: Type FormEvent
description: Target and control methods for form events.
---

# FormEvent

Synthetic form event passed to `onInput`, `onChange`, and other DOM event handlers:

| Field | Type | Description |
|-------|------|-------------|
| `target` | `EventTarget` | The DOM element receiving user interaction. |
| `preventDefault` | `(() => void)?` | Cancels default browser submission or action when provided. |
| `stopPropagation` | `(() => void)?` | Prevents bubbling of the event up the DOM tree. |



<!-- @include: ../../../.fragments/modules/web/types/formevent.md -->
