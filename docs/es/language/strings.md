---
title: Cadenas de texto
description: Literales de cadena, template literals, interpolación, texto multilínea y tipos de cadena literales en tyrus.
---

# Cadenas de texto

`string` es el tipo nativo de texto UTF-8 en tyrus. La sintaxis fuente sigue formas familiares de TypeScript mientras que la implementación de runtime es nativa.

## Cadenas con comillas

<!-- @include: ../../.fragments/language/strings/quoted-strings.md -->

El formateador normaliza las comillas según `quote_style`.

## Template literals

Usa template literals para interpolación y texto multilínea.

<!-- @include: ../../.fragments/language/strings/template-literals.md -->

Una interpolación puede llevar un especificador de formato después de `:` — `.Nf` fija un float en exactamente `N` decimales, y `0Nd` rellena un entero con ceros a la izquierda hasta un ancho total de `N` caracteres. `.Nf` exige un valor float y `0Nd` exige un valor entero; un desajuste es un error de compilación (`E0717`) que nombra el tipo requerido.

## Tipos de cadena literales

Los literales de cadena pueden participar en uniones literales y uniones etiquetadas.

<!-- @include: ../../.fragments/language/strings/literal-string-types.md -->

::: warning Los valores literales no son miembros de enum
Usa literales de cadena para dominios textuales cerrados pequeños. Usa `enum` cuando el dominio necesita miembros nombrados y semántica nativa de enum.
:::

## Propiedades de cadena

### length

<!-- @include: ../../.fragments/language/strings/length.md -->

## Métodos de cadena

### toUpperCase

<!-- @include: ../../.fragments/language/strings/toUpperCase.md -->

### toLowerCase

<!-- @include: ../../.fragments/language/strings/toLowerCase.md -->

### trim

<!-- @include: ../../.fragments/language/strings/trim.md -->

### trimStart

<!-- @include: ../../.fragments/language/strings/trimStart.md -->

### trimEnd

<!-- @include: ../../.fragments/language/strings/trimEnd.md -->

### includes

<!-- @include: ../../.fragments/language/strings/includes.md -->

### startsWith

<!-- @include: ../../.fragments/language/strings/startsWith.md -->

### endsWith

<!-- @include: ../../.fragments/language/strings/endsWith.md -->

### indexOf

<!-- @include: ../../.fragments/language/strings/indexOf.md -->

### lastIndexOf

<!-- @include: ../../.fragments/language/strings/lastIndexOf.md -->

### count

<!-- @include: ../../.fragments/language/strings/count.md -->

`count()` devuelve la longitud; `count(sub)` devuelve el número de ocurrencias no superpuestas de `sub` — las coincidencias avanzan tras cada acierto en vez de deslizarse byte a byte, así que `"aaa".count("aa")` es `1`, no `2`. Un `sub` vacío devuelve `0`.

### slice

<!-- @include: ../../.fragments/language/strings/slice.md -->

### substring

<!-- @include: ../../.fragments/language/strings/substring.md -->

### replace

<!-- @include: ../../.fragments/language/strings/replace.md -->

### repeat

<!-- @include: ../../.fragments/language/strings/repeat.md -->

### padStart

<!-- @include: ../../.fragments/language/strings/padStart.md -->

### padEnd

<!-- @include: ../../.fragments/language/strings/padEnd.md -->

### concat

<!-- @include: ../../.fragments/language/strings/concat.md -->

### charAt

<!-- @include: ../../.fragments/language/strings/charAt.md -->

### charCodeAt

<!-- @include: ../../.fragments/language/strings/charCodeAt.md -->

### split

<!-- @include: ../../.fragments/language/strings/split.md -->

### match

<!-- @include: ../../.fragments/language/strings/match.md -->

### matchAll

<!-- @include: ../../.fragments/language/strings/matchAll.md -->

### search

<!-- @include: ../../.fragments/language/strings/search.md -->

### chars

<!-- @include: ../../.fragments/language/strings/chars.md -->

## Trabajando con números

### parseInt

<!-- @include: ../../.fragments/language/strings/parseInt.md -->

### parseFloat

<!-- @include: ../../.fragments/language/strings/parseFloat.md -->

### toString

<!-- @include: ../../.fragments/language/strings/toString.md -->

## Integración con RegExp

Las cadenas funcionan de forma nativa con el tipo `RegExp`:

<!-- @include: ../../.fragments/language/strings/regexp-integration.md -->

## Ejemplos de Error

::: danger Tipo incompatible
Pasar un valor que no es string a métodos de cadena es un error de compilación:

<!-- @include: ../../.fragments/language/strings/error-toUpperCase.md -->

<!-- @include: ../../.fragments/language/strings/error-toUpperCase-output.md -->

:::

::: danger Los literales de cadena no son `char`
Un literal de cadena de múltiples caracteres no puede asignarse a `char`:

<!-- @include: ../../.fragments/language/strings/error-char.md -->

<!-- @include: ../../.fragments/language/strings/error-char-output.md -->

:::
