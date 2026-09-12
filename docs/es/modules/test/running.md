---
title: Ejecución de pruebas
description: Descubrimiento, opciones de línea de comandos y el informe.
---

# Ejecución de pruebas

## Descubrimiento

Un archivo de prueba es cualquier archivo cuyo nombre termina en `.test.tyr`, esté donde esté en el proyecto. `__tests__/` es la carpeta convencional para ellos, pero no obligatoria: una prueba también puede estar junto al código que cubre. `tyrus test` encuentra todos los archivos de prueba, omitiendo `target/`, `node_modules/` y los directorios ocultos, compila cada uno en su propio binario y lo ejecuta en su propio proceso, así que un archivo que falla de forma abrupta no detiene a los demás, y una ejecución con más de un archivo termina con un resumen combinado. Pasa un archivo para ejecutar solo ese archivo, o un directorio para ejecutar los archivos de prueba que contiene.

Solo un archivo de prueba puede importar `tyrus:test`. Un módulo de helpers de prueba compartidos que llama a `expect` es, por lo tanto, también un archivo de prueba: nómbralo `helpers.test.tyr`, impórtalo como `#/helpers.test`, y no aporta pruebas propias. El import se rechaza en cualquier otro lugar (`E0434`), incluso en un módulo auxiliar que una prueba importe, así que el runner que el módulo arma nunca llega a un binario de producción. `@test` tampoco es una forma de declarar pruebas, y se informa como un error que remite a los archivos `*.test.tyr`.

## Opciones

- `--filter <text>` conserva solo las pruebas cuya ruta completa `suite > name` contiene `<text>`.
- `--bail` se detiene en el primer fallo.
- `--ci` desactiva los colores, implica `--bail` y rechaza un archivo que enfoca pruebas con `.only`.
- `--color` acepta `auto` (el valor predeterminado, según la terminal y `NO_COLOR`), `always` o `never`. `--jobs <n>` compila y ejecuta esa cantidad de archivos de prueba a la vez, con un valor predeterminado igual al número de procesadores; `--sequential` es `--jobs 1`, y `--bail` lo implica, ya que detenerse en el primer fallo significa poco cuando otros archivos ya se están ejecutando. La salida se agrupa por archivo y se imprime en orden de descubrimiento, sin importar en qué orden terminaron los procesos. `--watch` ejecuta las pruebas y vuelve a ejecutarlas cada vez que cambia un archivo `.tyr` del proyecto, redescubriendo los archivos, de modo que una prueba creada durante la observación se incluye; la salida de compilación se ignora, un guardado es una ronda, y `--ci` no puede combinarse con él.
- `--release` compila las pruebas con optimizaciones.

<!-- @include: ../../../.fragments/tooling/cli/test-options.md -->

## Informe

Cada archivo imprime una línea por prueba, con sangría bajo sus suites, seguida de un resumen. Una prueba que falla imprime su mensaje debajo de su nombre, y el proceso termina con estado 1 cuando alguna prueba falla.

<!-- @include: ../../../.fragments/tooling/cli/test-report.md -->
