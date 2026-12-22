---
title: Show
description: Renderice hijos mientras una condición se cumple, y un fallback en caso contrario, en tyrus:web.
---

# Show

`<Show>` renderiza sus hijos mientras `when` es `true` y su `fallback` en caso contrario. Un `when` que lee una señal cambia de rama cada vez que la señal cambia.

<SignatureBlock label="Firma">Show(props: ShowProps): VNode</SignatureBlock>

## Props

| Prop | Tipo | Descripción |
|------|------|-------------|
| `when` | `boolean` | La condición. Los hijos se renderizan mientras es `true`. |
| `fallback` | `unknown?` | Lo que se renderiza mientras `when` es `false`. No se renderiza nada cuando se omite. |

Importe [`ShowProps`](./types/showprops.md) solo cuando una anotación de tipo necesite la interfaz de props.

## Ejemplo

<!-- @include: ../../../.fragments/modules/web/show/example.md -->

## Ciclo de Vida de la Rama

Cambiar de rama descarta la rama que sale: sus efectos y callbacks de limpieza se ejecutan, y las señales creadas dentro de ella se descartan. Seleccionar esa rama de nuevo la crea desde el principio. Vea [Ciclo de vida de los owners de componentes](./lifecycle.md#ciclo-de-vida-de-los-owners-de-componentes).
