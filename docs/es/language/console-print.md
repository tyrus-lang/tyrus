---
title: Console / Print
description: Escribiendo en stdout y stderr con console.log, console.error, console.warn, print y printRaw.
---

# Console / Print

tyrus ofrece dos formas equivalentes de escribir en la terminal: el objeto `console`, familiar de TypeScript/JavaScript, y las funciones ambiente `print`/`printRaw`, disponibles sin ningún import.

## console.log, console.error, console.warn

<!-- @include: ../../.fragments/language/console-print/console-methods.md -->

`console.log` escribe en stdout. `console.error` y `console.warn` escriben en stderr. Todo argumento debe ser imprimible: primitivos (`string`, los tipos numéricos, `boolean`, `char`), expresiones regulares, arrays y tuplas de valores imprimibles, e interfaces/objetos, que se imprimen como `{ campo: valor, ... }`.

Varios argumentos se unen con un único espacio en la misma línea, con un `\n` final siempre incluido.

## Color en `warn` y `error`

En una terminal, `console.warn` colorea toda su línea de amarillo y `console.error` la colorea de rojo -- abierto antes del primer argumento y reiniciado después del último, así que los espacios entre argumentos también quedan coloreados:

<!-- @include: ../../.fragments/language/console-print/color.md -->

::: tip La misma precedencia que styleText
La decisión de colorear se toma una vez por proceso a partir de la detección de terminal del propio `stderr`. `NO_COLOR` (no vacío) gana, luego `FORCE_COLOR`, si no detección de TTY -- la misma precedencia que [styleText](/es/modules/utils/style-text) ya documenta. `console.log`, `print` y `printRaw` nunca colorean.
:::

## print

`print` es una función global ambiente — no requiere import, igual que `assert` siempre está disponible. Se comporta exactamente igual que `console.log`: los mismos tipos de argumento aceptados, los mismos argumentos unidos por espacio, el mismo `\n` final y el mismo destino (stdout).

<!-- @include: ../../.fragments/language/console-print/print.md -->

::: tip print y console.log comparten el mismo camino de código
`print` y `console.log` compilan exactamente a la misma secuencia de escrituras. Ninguno es más rápido que el otro -- elige el que se lea mejor en el punto de llamada.
:::

## printRaw

`printRaw` es `print` sin el `\n` final. Llamadas consecutivas caen en la misma línea de la terminal, lo cual es útil para indicadores de progreso o para construir la salida poco a poco:

<!-- @include: ../../.fragments/language/console-print/print-raw.md -->

## Nombres reservados

`console`, `print`, `printRaw`, `printCR`, `assert`, `assertEqual` y `assertThrows` son reservados. Lexan como identificadores comunes, no como keywords del lenguaje, pero una declaración que reutilice uno de estos nombres -- función, variable, tipo, parámetro, catch binding, alias de import o nombre desestructurado -- es rechazada (`E0003`), exactamente igual que una keyword reservada de verdad, como `const` o `throw`. Esto garantiza que la misma llamada siempre signifique lo mismo, en todo archivo:

<!-- @include: ../../.fragments/language/console-print/reserved-names.md -->
