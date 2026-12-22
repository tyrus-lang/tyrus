---
title: Conditional Rendering
description: Choose what a component renders with a ternary, an empty fragment, Show, or Switch and Match in tyrus:web.
---

# Conditional Rendering

A component chooses what to render with an expression that can change: a ternary for two branches, [`<Show>`](./show.md) for one condition with a fallback, and [`<Switch>` with `<Match>`](./switch.md) for several conditions. Each one follows the signals it reads and switches branches when they change.

## Ternary

`condition ? a : b` chooses between two values: two texts, two elements, or one of each. Written in JSX, it is evaluated again whenever a signal it reads changes.

<!-- @include: ../../.fragments/modules/web/conditional-rendering/ternary.md -->

`<Show when={condition} fallback={b}>a</Show>` is the same choice written as a component: it renders its children while the condition holds and its `fallback` otherwise. The buttons above, written with `<Show>`:

<!-- @include: ../../.fragments/modules/web/conditional-rendering/ternary-show.md -->

## Rendering Nothing

An empty fragment, `<></>`, renders nothing. Use it as the branch of a ternary that should leave no element behind:

<!-- @include: ../../.fragments/modules/web/conditional-rendering/nothing.md -->

## Show

`<Show when={condition}>` renders its children while the condition holds and its `fallback` otherwise. It accepts several children, which keeps one condition from being repeated on each of them. See [Show](./show.md).

## Switch and Match

`<Switch>` renders the first `<Match>` whose `when` holds, or its `fallback` when none does. See [Switch and Match](./switch.md).

## `&&` Does Not Render

`&&` combines two `boolean` values and produces a `boolean`; it does not render its right operand. An element written after `&&` is refused by `tyrus check`:

::: danger error
<!-- @include: ../../.fragments/modules/web/conditional-rendering/and.md -->
:::

Write `condition ? <element /> : <></>`, or wrap the element in `<Show when={condition}>`. The editor offers the first rewrite as a Quick Fix.

## `if` in the Component Body

The body of a component runs once, when the component is created. An `if` there reads its condition one time: the component keeps the branch it chose first and does not follow later changes of the signal.

<!-- @include: ../../.fragments/modules/web/conditional-rendering/if-once.md -->

Write the condition inside the returned JSX, where it is read again on every change:

<!-- @include: ../../.fragments/modules/web/conditional-rendering/if-fixed.md -->
