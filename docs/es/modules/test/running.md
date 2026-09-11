---
title: Ejecución de pruebas
description: Descubrimiento, opciones de línea de comandos y el informe.
---

# Ejecución de pruebas

## Descubrimiento

`tyrus test` ejecuta `src/main.tyr` y todos los archivos `*.test.tyr` dentro de `src/` y `tests/`. Cada archivo se compila en su propio binario y se ejecuta en su propio proceso, así que un archivo que falla de forma abrupta no detiene a los demás, y una ejecución con más de un archivo termina con un resumen combinado. Cuando existen archivos de prueba y `src/main.tyr` no declara pruebas, queda fuera. Pasa una ruta para ejecutar un solo archivo.

## Opciones

- `--filter <text>` conserva solo las pruebas cuya ruta completa `suite > name` contiene `<text>`.
- `--bail` se detiene en el primer fallo.
- `--ci` desactiva los colores, implica `--bail` y rechaza un archivo que enfoca pruebas con `.only`.
- `--color` acepta `auto` (el valor predeterminado, según la terminal y `NO_COLOR`), `always` o `never`.
- `--release` compila las pruebas con optimizaciones.

<!-- @include: ../../../.fragments/tooling/cli/test-options.md -->

## Informe

Cada archivo imprime una línea por prueba, con sangría bajo sus suites, seguida de un resumen. Una prueba que falla imprime su mensaje debajo de su nombre, y el proceso termina con estado 1 cuando alguna prueba falla.

<!-- @include: ../../../.fragments/tooling/cli/test-report.md -->
