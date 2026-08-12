---
title: Switch
description: Literal switch statements, defaults, duplicate-case diagnostics, and when to prefer match.
---

# Switch

`switch` is the familiar TypeScript-like control-flow statement for comparing one subject against literal cases.

<!-- @include: ../.fragments/language/switch/basic-switch.md -->

::: tip Use switch for simple dispatch
Use `switch` when the subject is a primitive value and each branch is a literal equality check.
:::

## Fallthrough and Break

As in TypeScript, execution falls through from a matched case into each following body. Use `break` to exit the nearest `switch` (or loop). Omitting it is useful when multiple cases share behavior:

<!-- @include: ../.fragments/language/switch/fallthrough.md -->

With `"admin"`, this prints both `privileged` and `authenticated`. `continue` inside a `switch` still advances the nearest enclosing loop. Unlike `switch`, [`match`](./pattern-matching.md) never falls through.

## Duplicate Cases

The linter reports repeated cases because the second branch is unreachable.

::: danger error
<!-- @include: ../.fragments/language/switch/duplicate-case.md -->
:::

::: danger error
<!-- @include: ../.fragments/language/switch/duplicate-case-error.md -->
:::

## Switch vs Match

Use [`match`](./pattern-matching.md) when the branch needs destructuring, guarded arms, or narrowing over a tagged union. Use `switch` to dispatch over an enum or a literal value.

<!-- @include: ../.fragments/language/switch/enum-switch.md -->

::: warning Match patterns are not enum members
A `match` pattern is a wildcard, a binding, an object pattern, or a literal. An enum member such as `PaymentStatus.Paid` is not a pattern, so dispatch over an enum with `switch` and keep `match` for tagged unions and guarded arms.
:::
