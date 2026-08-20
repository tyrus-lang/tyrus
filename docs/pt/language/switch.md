---
title: Switch
description: Statements switch literais, defaults, diagnósticos de case duplicado e quando preferir match.
---

# Switch

`switch` é o statement de controle de fluxo familiar em estilo TypeScript-like para comparar um subject com cases literais.

<!-- @include: ../../.fragments/language/switch/basic-switch.md -->

::: tip Use switch para dispatch simples
Use `switch` quando o subject é um valor primitivo e cada branch é uma checagem de igualdade literal.
:::

## Fallthrough e break

Como no TypeScript, a execução continua do case correspondente para cada body seguinte. Use `break` para sair do `switch` (ou loop) mais próximo. Omiti-lo é útil quando vários cases compartilham comportamento:

<!-- @include: ../../.fragments/language/switch/fallthrough.md -->

Com `"admin"`, isso imprime `privileged` e `authenticated`. Um `continue` dentro de um `switch` ainda avança o loop envolvente mais próximo. Diferentemente de `switch`, [`match`](./pattern-matching.md) nunca tem fallthrough.

## Cases duplicados

O linter reporta cases repetidos porque o segundo branch é inalcançável.

::: danger error
<!-- @include: ../../.fragments/language/switch/duplicate-case.md -->
:::

::: danger error
<!-- @include: ../../.fragments/language/switch/duplicate-case-error.md -->
:::

## Switch vs Match

Use [`match`](./pattern-matching.md) quando o branch precisa de destructuring, guarded arms ou narrowing sobre uma tagged union. Use `switch` para fazer dispatch sobre um enum ou um valor literal.

<!-- @include: ../../.fragments/language/switch/enum-switch.md -->

::: warning Padrões de match não são membros de enum
Um padrão de `match` é um wildcard, um binding, um object pattern ou um literal. Um membro de enum como `PaymentStatus.Paid` não é um padrão, então faça o dispatch sobre um enum com `switch` e reserve o `match` para tagged unions e guarded arms.
:::