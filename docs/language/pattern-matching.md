---
title: Pattern Matching
description: match expressions, guarded arms, wildcard arms, union narrowing, and exhaustiveness.
---

# Pattern Matching

`match` is a native tyrus control-flow form. It is intentionally different from TypeScript, which has no built-in pattern matching syntax.

## Match over Unions

<!-- @include: ../.fragments/language/pattern-matching/match-over-unions.md -->

Supported patterns include literal matches, wildcard `_`, capture bindings, guarded arms and object destructuring with literal field matching. Array patterns are parsed but currently rejected until array-pattern codegen is implemented.

## Exhaustiveness

For closed subjects such as enum, boolean, literal union and tagged union values, `match` should cover every variant or include `_`. Unreachable arms are reported as warnings.

::: tip Switch has a dedicated page
Use [`switch`](./switch.md) for literal dispatch over primitive values. Use `match` when destructuring, narrowing or exhaustiveness matters.
:::
