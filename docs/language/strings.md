---
title: Strings
description: String literals, template literals, interpolation, multiline text, and literal string types in tyrus.
---

# Strings

`string` is the native UTF-8 text type in tyrus. Source syntax follows familiar TypeScript shapes while the runtime implementation is native.

## Quoted Strings

<!-- @include: ../.fragments/language/strings/quoted-strings.md -->

The formatter normalizes quotes according to `quote_style`.

## Template Literals

Use template literals for interpolation and multiline text.

<!-- @include: ../.fragments/language/strings/template-literals.md -->

An interpolation may carry a format specifier after `:` — `.Nf` fixes a float to exactly `N` decimal places, and `0Nd` zero-pads an integer to a total width of `N` characters. `.Nf` requires a float value and `0Nd` requires an integer value; a mismatch is a compile error (`E0717`) naming the required kind.

## Literal String Types

String literals can participate in literal unions and tagged unions.

<!-- @include: ../.fragments/language/strings/literal-string-types.md -->

::: warning Literal values are not enum members
Use literal strings for small closed text domains. Use `enum` when the domain needs named members and native enum semantics.
:::

## String Properties

### length

<!-- @include: ../.fragments/language/strings/length.md -->

## String Methods

### toUpperCase

<!-- @include: ../.fragments/language/strings/toUpperCase.md -->

### toLowerCase

<!-- @include: ../.fragments/language/strings/toLowerCase.md -->

### trim

<!-- @include: ../.fragments/language/strings/trim.md -->

### trimStart

<!-- @include: ../.fragments/language/strings/trimStart.md -->

### trimEnd

<!-- @include: ../.fragments/language/strings/trimEnd.md -->

### includes

<!-- @include: ../.fragments/language/strings/includes.md -->

### startsWith

<!-- @include: ../.fragments/language/strings/startsWith.md -->

### endsWith

<!-- @include: ../.fragments/language/strings/endsWith.md -->

### indexOf

<!-- @include: ../.fragments/language/strings/indexOf.md -->

### lastIndexOf

<!-- @include: ../.fragments/language/strings/lastIndexOf.md -->

### count

<!-- @include: ../.fragments/language/strings/count.md -->

`count()` returns the length; `count(sub)` returns the number of non-overlapping occurrences of `sub` — matches advance past each hit rather than sliding one byte at a time, so `"aaa".count("aa")` is `1`, not `2`. An empty `sub` returns `0`.

### slice

<!-- @include: ../.fragments/language/strings/slice.md -->

### substring

<!-- @include: ../.fragments/language/strings/substring.md -->

### replace

<!-- @include: ../.fragments/language/strings/replace.md -->

### repeat

<!-- @include: ../.fragments/language/strings/repeat.md -->

### padStart

<!-- @include: ../.fragments/language/strings/padStart.md -->

### padEnd

<!-- @include: ../.fragments/language/strings/padEnd.md -->

### concat

<!-- @include: ../.fragments/language/strings/concat.md -->

### charAt

<!-- @include: ../.fragments/language/strings/charAt.md -->

### charCodeAt

<!-- @include: ../.fragments/language/strings/charCodeAt.md -->

### split

<!-- @include: ../.fragments/language/strings/split.md -->

### match

<!-- @include: ../.fragments/language/strings/match.md -->

### matchAll

<!-- @include: ../.fragments/language/strings/matchAll.md -->

### search

<!-- @include: ../.fragments/language/strings/search.md -->

### chars

<!-- @include: ../.fragments/language/strings/chars.md -->

## Working with Numbers

### parseInt

<!-- @include: ../.fragments/language/strings/parseInt.md -->

### parseFloat

<!-- @include: ../.fragments/language/strings/parseFloat.md -->

### toString

<!-- @include: ../.fragments/language/strings/toString.md -->

## RegExp Integration

Strings work natively with the `RegExp` type:

<!-- @include: ../.fragments/language/strings/regexp-integration.md -->

## Error Examples

::: danger Type mismatch
Passing a non-string to string methods is a compile error:

<!-- @include: ../.fragments/language/strings/error-toUpperCase.md -->

<!-- @include: ../.fragments/language/strings/error-toUpperCase-output.md -->

:::

::: danger String literals are not `char`
A multi-character string literal cannot be assigned to `char`:

<!-- @include: ../.fragments/language/strings/error-char.md -->

<!-- @include: ../.fragments/language/strings/error-char-output.md -->

:::
