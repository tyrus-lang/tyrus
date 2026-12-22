---
title: Switch and Match
description: Render the first branch whose condition holds, or a fallback, in tyrus:web.
---

# Switch and Match

`<Switch>` chooses one of several branches. It reads its `<Match>` children in order and renders the children of the first whose `when` is `true`. When none is, it renders its `fallback`, or nothing.

<SignatureBlock label="Signature">Switch(props: SwitchProps): VNode
Match(props: MatchProps): VNode</SignatureBlock>

## Props

| Prop | Type | Description |
|------|------|-------------|
| `fallback` (`<Switch>`) | `unknown?` | What renders when no `<Match>` holds. Nothing renders when it is omitted. |
| `when` (`<Match>`) | `boolean` | The condition of this branch. The first `<Match>` whose condition is `true` renders its children. |

Import [`SwitchProps`](./types/switchprops.md) and [`MatchProps`](./types/matchprops.md) only when a type annotation needs the props interfaces.

## Example

<!-- @include: ../../.fragments/modules/web/switch/example.md -->

## Only Direct `<Match>` Children

`<Switch>` reads only the `<Match>` elements written directly inside it. A component, an expression, or a fragment inside `<Switch>` is refused with [`E3326`](../../language/errors.md), and a `<Match>` written anywhere else, such as in the component below, is refused with [`E3327`](../../language/errors.md):

::: danger error
<!-- @include: ../../.fragments/modules/web/switch/refused.md -->
:::

Write each `<Match>` inside the `<Switch>` itself, and put what varies between branches in the children of each `<Match>`.

## Branch Lifetime

Changing branches disposes the branch that leaves: its effects and cleanup callbacks run, and the signals created inside it are discarded. Selecting that branch again creates it from the start. See [Component Owner Lifetimes](./lifecycle.md#component-owner-lifetimes).
