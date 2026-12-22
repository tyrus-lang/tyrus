---
title: Tipo EventTarget
description: Un elemento de la página, tal como lo entregan los eventos y `queryElement`.
---

# EventTarget

Un elemento de la página. Todo evento lleva dos de ellos, y [`queryElement`](../dom.md) encuentra uno por su selector:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `id` | `string` | El atributo `id`, o una cadena vacía. |
| `value` | `string` | Texto actual de un control de formulario. |
| `checked` | `boolean?` | Estado de una casilla o botón de opción. |
| `name` | `string?` | El atributo `name` de un control de formulario. |
| `files` | [`WebFile[]?`](./webfile.md) | Los archivos elegidos en un `<input type="file">`. |
| `scrollTop`, `scrollLeft` | `f64` | Cuánto está desplazado el contenido. Se pueden asignar. |
| `scrollHeight`, `scrollWidth` | `f64` | Tamaño de todo el contenido, incluso lo que no se ve. |
| `clientHeight`, `clientWidth` | `f64` | Tamaño de la parte visible, sin bordes ni barras de desplazamiento. |
| `scrollBy` | `(x: f64, y: f64) => void` | Desplaza el contenido una distancia. |
| `scrollTo` | `(x: f64, y: f64) => void` | Desplaza el contenido hasta una posición. |
| `contains` | `(other: EventTarget?) => boolean` | Si `other` es este elemento o está dentro de él; `false` cuando `other` está ausente. |
| `closest` | `(selector: string) => EventTarget?` | El elemento más cercano que coincide, empezando por este y subiendo. |
| `setPointerCapture` | `(pointerId: i32) => void` | Envía todos los eventos de ese puntero a este elemento hasta que se libere. |
| `releasePointerCapture` | `(pointerId: i32) => void` | Termina la captura. |
| `hasPointerCapture` | `(pointerId: i32) => boolean` | Si este elemento está capturando ese puntero. |

<!-- @include: ../../../../.fragments/modules/web/types/eventtarget.md -->
