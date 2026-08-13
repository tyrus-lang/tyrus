---
title: Switch
description: Statements switch literales, defaults, diagnósticos de case duplicado y cuándo preferir match.
---

# Switch

`switch` es el statement de control de flujo familiar en estilo TypeScript-like para comparar un subject con cases literales.

<!-- @include: ../../.fragments/language/switch/basic-switch.md -->

::: tip Usa switch para dispatch simple
Usa `switch` cuando el subject es un valor primitivo y cada branch es una comprobación de igualdad literal.
:::

## Fallthrough y break

Como en TypeScript, la ejecución continúa desde el case coincidente hacia cada body siguiente. Usa `break` para salir del `switch` (o loop) más cercano. Omitirlo es útil cuando varios cases comparten comportamiento:

<!-- @include: ../../.fragments/language/switch/fallthrough.md -->

Con `"admin"`, esto imprime `privileged` y `authenticated`. Un `continue` dentro de un `switch` todavía avanza el loop envolvente más cercano. A diferencia de `switch`, [`match`](./pattern-matching.md) nunca tiene fallthrough.

## Cases duplicados

El linter reporta cases repetidos porque el segundo branch es inalcanzable.

::: danger error
<!-- @include: ../../.fragments/language/switch/duplicate-case.md -->
:::

::: danger error
<!-- @include: ../../.fragments/language/switch/duplicate-case-error.md -->
:::

## Switch vs Match

Usa [`match`](./pattern-matching.md) cuando el branch necesita destructuring, guarded arms o narrowing sobre una tagged union. Usa `switch` para hacer dispatch sobre un enum o un valor literal.

<!-- @include: ../../.fragments/language/switch/enum-switch.md -->

::: warning Los patrones de match no son miembros de enum
Un patrón de `match` es un wildcard, un binding, un object pattern o un literal. Un miembro de enum como `PaymentStatus.Paid` no es un patrón, así que haz el dispatch sobre un enum con `switch` y reserva `match` para tagged unions y guarded arms.
:::
