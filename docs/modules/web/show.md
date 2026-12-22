---
title: Show
description: Render children while a condition holds, and a fallback otherwise, in tyrus:web.
---

# Show

`<Show>` renders its children while `when` is `true` and its `fallback` otherwise. A `when` that reads a signal switches branches whenever the signal changes.

<SignatureBlock label="Signature">Show(props: ShowProps): VNode</SignatureBlock>

## Props

| Prop | Type | Description |
|------|------|-------------|
| `when` | `boolean` | The condition. The children render while it is `true`. |
| `fallback` | `unknown?` | What renders while `when` is `false`. Nothing renders when it is omitted. |

Import [`ShowProps`](./types/showprops.md) only when a type annotation needs the props interface.

## Example

<!-- @include: ../../.fragments/modules/web/show/example.md -->

## Branch Lifetime

Changing branches disposes the branch that leaves: its effects and cleanup callbacks run, and the signals created inside it are discarded. Selecting that branch again creates it from the start. See [Component Owner Lifetimes](./lifecycle.md#component-owner-lifetimes).
