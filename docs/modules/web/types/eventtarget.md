---
title: Type EventTarget
description: An element of the page, as events and `queryElement` deliver it.
---

# EventTarget

An element of the page. Every event carries two of them, and [`queryElement`](../dom.md) finds one by selector:

| Field | Type | Description |
|-------|------|-------------|
| `id` | `string` | The `id` attribute, or an empty string. |
| `value` | `string` | Current text of a form control. |
| `checked` | `boolean?` | State of a checkbox or radio button. |
| `name` | `string?` | The `name` attribute of a form control. |
| `files` | [`WebFile[]?`](./webfile.md) | The files chosen in an `<input type="file">`. |
| `scrollTop`, `scrollLeft` | `f64` | How far the content is scrolled. Assignable. |
| `scrollHeight`, `scrollWidth` | `f64` | Size of the whole content, including what is out of view. |
| `clientHeight`, `clientWidth` | `f64` | Size of the visible part, without borders and scrollbars. |
| `scrollBy` | `(x: f64, y: f64) => void` | Scrolls the content by a distance. |
| `scrollTo` | `(x: f64, y: f64) => void` | Scrolls the content to a position. |
| `contains` | `(other: EventTarget?) => boolean` | Whether `other` is this element or is inside it; `false` when `other` is absent. |
| `closest` | `(selector: string) => EventTarget?` | The nearest element that matches, starting from this one and going up. |
| `setPointerCapture` | `(pointerId: i32) => void` | Sends every event of that pointer to this element until it is released. |
| `releasePointerCapture` | `(pointerId: i32) => void` | Ends the capture. |
| `hasPointerCapture` | `(pointerId: i32) => boolean` | Whether this element is capturing that pointer. |

<!-- @include: ../../../.fragments/modules/web/types/eventtarget.md -->
