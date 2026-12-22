---
title: Renderizado Condicional
description: Elija lo que renderiza un componente con un ternario, un fragmento vacío, Show o Switch y Match en tyrus:web.
---

# Renderizado Condicional

Un componente elige qué renderizar con una expresión que puede cambiar: un ternario para dos ramas, [`<Show>`](./show.md) para una condición con fallback, y [`<Switch>` con `<Match>`](./switch.md) para varias condiciones. Cada uno sigue las señales que lee y cambia de rama cuando cambian.

## Ternario

`condición ? a : b` elige entre dos valores: dos textos, dos elementos o uno de cada. Escrito en JSX, se evalúa de nuevo cada vez que cambia una señal que lee.

<!-- @include: ../../../.fragments/modules/web/conditional-rendering/ternary.md -->

`<Show when={condición} fallback={b}>a</Show>` es la misma elección escrita como componente: renderiza sus hijos mientras la condición se cumple y su `fallback` en caso contrario. Los botones de arriba, escritos con `<Show>`:

<!-- @include: ../../../.fragments/modules/web/conditional-rendering/ternary-show.md -->

## No Renderizar Nada

Un fragmento vacío, `<></>`, no renderiza nada. Úselo como la rama de un ternario que no debe dejar ningún elemento:

<!-- @include: ../../../.fragments/modules/web/conditional-rendering/nothing.md -->

## Show

`<Show when={condición}>` renderiza sus hijos mientras la condición se cumple y su `fallback` en caso contrario. Acepta varios hijos, lo que evita repetir la misma condición en cada uno. Vea [Show](./show.md).

## Switch y Match

`<Switch>` renderiza el primer `<Match>` cuyo `when` se cumple, o su `fallback` cuando ninguno se cumple. Vea [Switch y Match](./switch.md).

## `&&` No Renderiza

`&&` combina dos valores `boolean` y produce un `boolean`; no renderiza su operando derecho. Un elemento escrito después de `&&` es rechazado por `tyrus check`:

::: danger error
<!-- @include: ../../../.fragments/modules/web/conditional-rendering/and.md -->
:::

Escriba `condición ? <elemento /> : <></>` o envuelva el elemento en `<Show when={condición}>`. El editor ofrece la primera reescritura como Quick Fix.

## `if` en el Cuerpo del Componente

El cuerpo de un componente se ejecuta una vez, cuando se crea el componente. Un `if` allí lee su condición una sola vez: el componente mantiene la rama que eligió primero y no sigue los cambios posteriores de la señal.

<!-- @include: ../../../.fragments/modules/web/conditional-rendering/if-once.md -->

Escriba la condición dentro del JSX devuelto, donde se lee de nuevo en cada cambio:

<!-- @include: ../../../.fragments/modules/web/conditional-rendering/if-fixed.md -->
