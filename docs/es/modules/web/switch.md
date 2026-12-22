---
title: Switch y Match
description: Renderice la primera rama cuya condición se cumple, o un fallback, en tyrus:web.
---

# Switch y Match

`<Switch>` elige una entre varias ramas. Lee sus hijos `<Match>` en orden y renderiza los hijos del primero cuyo `when` es `true`. Cuando ninguno lo es, renderiza su `fallback`, o nada.

<SignatureBlock label="Firma">Switch(props: SwitchProps): VNode
Match(props: MatchProps): VNode</SignatureBlock>

## Props

| Prop | Tipo | Descripción |
|------|------|-------------|
| `fallback` (`<Switch>`) | `unknown?` | Lo que se renderiza cuando ningún `<Match>` se cumple. No se renderiza nada cuando se omite. |
| `when` (`<Match>`) | `boolean` | La condición de esta rama. El primer `<Match>` cuya condición es `true` renderiza sus hijos. |

Importe [`SwitchProps`](./types/switchprops.md) y [`MatchProps`](./types/matchprops.md) solo cuando una anotación de tipo necesite las interfaces de props.

## Ejemplo

<!-- @include: ../../../.fragments/modules/web/switch/example.md -->

## Solo Hijos `<Match>` Directos

`<Switch>` lee solo los elementos `<Match>` escritos directamente dentro de él. Un componente, una expresión o un fragmento dentro de `<Switch>` se rechaza con [`E3326`](../../language/errors.md), y un `<Match>` escrito en cualquier otro lugar, como en el componente de abajo, se rechaza con [`E3327`](../../language/errors.md):

::: danger error
<!-- @include: ../../../.fragments/modules/web/switch/refused.md -->
:::

Escriba cada `<Match>` dentro del propio `<Switch>` y ponga lo que varía entre ramas en los hijos de cada `<Match>`.

## Ciclo de Vida de la Rama

Cambiar de rama descarta la rama que sale: sus efectos y callbacks de limpieza se ejecutan, y las señales creadas dentro de ella se descartan. Seleccionar esa rama de nuevo la crea desde el principio. Vea [Ciclo de vida de los owners de componentes](./lifecycle.md#ciclo-de-vida-de-los-owners-de-componentes).
