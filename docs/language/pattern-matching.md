---
title: Pattern Matching
description: match expressions, guarded arms, wildcard arms, union narrowing, and exhaustiveness.
---

# Pattern Matching

`match` is a native tyrus control-flow form. It is intentionally different from TypeScript, which has no built-in pattern matching syntax.

Arms use `pattern => body` directly. For a single returned expression, use the compact form `pattern => expression;`; its semicolon is required. Block arms remain supported, and their trailing semicolon is optional. Parentheses around a pattern are optional for every supported pattern, so both `"ready" =>` and `("ready") =>` are equivalent.

```tyrus
function label(score: i32): string {
    match (score) {
        90..=100 => "A";
        _ => { return "F" }
    }
}
```

## Match over Unions

<!-- @include: ../.fragments/language/pattern-matching/match-over-unions.md -->

Supported patterns include literal matches, wildcard `_`, capture bindings, guarded arms and object destructuring with literal field matching. Array patterns are parsed but currently rejected until array-pattern codegen is implemented.

## Literal Matching

Match directly against constant values like strings, numbers, or booleans.

<!-- @include: ../.fragments/language/pattern-matching/literal-match.md -->

## Range Patterns

Match a numeric or `char` value against a bounded interval: `a..b` excludes `b`, `a..=b` includes it, and either bound may be omitted for an open range (`..b`, `a..`). A range bound must be assignable to the subject's own type — matching a `string` against a numeric range is a compile error.

<!-- @include: ../.fragments/language/pattern-matching/range-pattern.md -->

An empty or inverted range (`10..5`) is a warning, not an error — it simply never matches, the same as any other unreachable arm. Detecting overlapping arms and verifying exhaustiveness for a finite numeric type (`u8`, for example) are deliberate scope decisions, not gaps: both remain open, tracked refinements rather than required behavior.

## Binding Patterns

Capture matched values into variables for use in the arm body.

<!-- @include: ../.fragments/language/pattern-matching/binding-pattern.md -->

## Wildcard Pattern

Use `_` to match any value that wasn't matched by previous arms.

<!-- @include: ../.fragments/language/pattern-matching/wildcard-pattern.md -->

## Guarded Arms

Add `if` conditions to arms for more specific matching.

<!-- @include: ../.fragments/language/pattern-matching/guard-pattern.md -->

## Object Destructuring

Destructure objects and match against specific field values.

<!-- @include: ../.fragments/language/pattern-matching/object-destructure.md -->

## Combined Patterns

Combine type narrowing, guards, and literal matching for complex logic.

<!-- @include: ../.fragments/language/pattern-matching/combined-patterns.md -->

## Exhaustiveness

For closed subjects such as enum, boolean, literal union and tagged union values, `match` should cover every variant or include `_`. Unreachable arms are reported as warnings.

::: tip Switch has a dedicated page
Use [`switch`](./switch.md) for literal dispatch over primitive values. Use `match` when destructuring, narrowing or exhaustiveness matters.
:::
