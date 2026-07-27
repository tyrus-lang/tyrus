---
title: Strings
description: Literais de string, template literals, interpolação, texto multiline e tipos string literais em tyrus.
---

# Strings

`string` é o tipo nativo de texto UTF-8 no tyrus. A sintaxe fonte segue formas familiares do TypeScript enquanto a implementação de runtime é nativa.

## Strings com aspas

<!-- @include: ../../.fragments/language/strings/quoted-strings.md -->

O formatter normaliza aspas conforme `quote_style`.

## Template literals

Use template literals para interpolação e texto multiline.

<!-- @include: ../../.fragments/language/strings/template-literals.md -->

Uma interpolação pode carregar um especificador de formato depois de `:` — `.Nf` fixa um float em exatamente `N` casas decimais, e `0Nd` preenche um inteiro com zeros à esquerda até uma largura total de `N` caracteres. `.Nf` exige um valor float e `0Nd` exige um valor inteiro; uma incompatibilidade é um erro de compilação (`E0717`) que nomeia o tipo exigido.

## Tipos string literais

String literals podem participar de unions literais e tagged unions.

<!-- @include: ../../.fragments/language/strings/literal-string-types.md -->

::: warning Valores literais não são membros de enum
Use strings literais para pequenos domínios textuais fechados. Use `enum` quando o domínio precisa de membros nomeados e semântica nativa de enum.
:::

## Propriedades de string

### length

<!-- @include: ../../.fragments/language/strings/length.md -->

## Métodos de string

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

`count()` retorna o comprimento; `count(sub)` retorna o número de ocorrências não sobrepostas de `sub` — os matches avançam a cada acerto em vez de deslizar byte a byte, então `"aaa".count("aa")` é `1`, não `2`. Um `sub` vazio retorna `0`.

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

## Trabalhando com números

### parseInt

<!-- @include: ../../.fragments/language/strings/parseInt.md -->

### parseFloat

<!-- @include: ../../.fragments/language/strings/parseFloat.md -->

### toString

<!-- @include: ../../.fragments/language/strings/toString.md -->

## Integração com RegExp

Strings trabalham nativamente com o tipo `RegExp`:

<!-- @include: ../../.fragments/language/strings/regexp-integration.md -->

## Exemplos de Erro

::: danger Tipo incompatível
Passar um valor não-string para métodos de string é erro de compilação:

<!-- @include: ../../.fragments/language/strings/error-toUpperCase.md -->

<!-- @include: ../../.fragments/language/strings/error-toUpperCase-output.md -->

:::

::: danger Literais de string não são `char`
Um literal de string com múltiplos caracteres não pode ser atribuído a `char`:

<!-- @include: ../../.fragments/language/strings/error-char.md -->

<!-- @include: ../../.fragments/language/strings/error-char-output.md -->

:::