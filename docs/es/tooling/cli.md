---
title: CLI
description: Interfaz de línea de comandos de tyrus para scaffold, check, build, run, formatter, linter e integración con editor.
---

# CLI

La CLI Tyrus compila, ejecuta, formatea, analiza y crea scaffolds de proyectos Tyrus.

## Crear un proyecto

<!-- @include: ../../.fragments/tooling/cli-create-project.md -->

Usa `--target` cuando ya sabes la forma del proyecto.

<!-- @include: ../../.fragments/tooling/cli-target-flags.md -->

Ejecuta `tyrus new` sin información suficiente para usar el flujo interactivo. La CLI pregunta el nombre del proyecto y el target, luego escribe la estructura del proyecto.

::: tip Proyectos API
`tyrus new --target api` crea estructura orientada a API y defaults de lint para capas route, controller, service y repository.
:::

## Comandos comunes

<!-- @include: ../../.fragments/tooling/cli-common-commands.md -->

## Comandos de proyecto

| Comando | Finalidad |
|---------|-----------|
| `tyrus new [name] [--target script\|cli\|api]` | Crea un nuevo proyecto, de forma interactiva cuando falta información. |
| `tyrus --init` | Agrega claves default ausentes en `tyrus.json` preservando valores existentes. |
| `tyrus info` | Imprime metadatos del proyecto. |
| `tyrus check` | Hace parse, type-check y borrow-check sin generar binario nativo. |
| `tyrus build [--release] [--rotate-seal-key] [--pgo-generate\|--pgo-use]` | Compila el proyecto. |
| `tyrus pgo-merge` | Fusiona los perfiles que una ejecución instrumentada escribió en un archivo. |
| `tyrus run [<path>] [--release] [--rotate-seal-key] [-- <args>...]` | Compila y ejecuta `src/main.tyr`, o el archivo especificado como entrada independiente; los argumentos después de `--` se pasan al programa. |
| `tyrus test [--release]` | Ejecuta funciones marcadas para el test harness. |
| `tyrus watch [--run\|--test\|--command <cmd>] [--debounce <ms>] [--clear]` | Compila de nuevo cada vez que cambia un archivo `.tyr` o el `tyrus.json`; `--run` inicia el programa tras cada build exitoso, `--test` ejecuta las pruebas y `--command` ejecuta un comando de shell en su lugar. |
| `tyrus dev [--debounce <ms>] [--clear]` | Vuelve a compilar y reinicia el proyecto después de cada cambio de fuente usando el mismo watcher y la misma sustitución ordenada de proceso que `tyrus watch --run`. |

Pasa una ruta de fuente a `tyrus run` para ejecutar un archivo separado sin cambiar `src/main.tyr`. Esto es útil para experimentos rápidos y ejemplos que contienen statements de nivel superior:

<!-- @include: ../../.fragments/tooling/cli/project-commands.md -->

Sin una ruta, `tyrus run` sigue compilando y ejecutando `src/main.tyr`.

`tyrus watch` observa `src/` (y `tests/` con `--test`) y espera `--debounce` milisegundos, 300 por defecto, para que un guardado que toca varios archivos inicie un solo ciclo. Un build que falla imprime sus diagnósticos y sigue observando. Con `--run`, el programa del ciclo anterior se detiene antes del siguiente build, así que un servidor libera su puerto. `target/` y `.git` siempre se ignoran; lista otras rutas en un archivo `.tyrusignore` en la raíz del proyecto, una por línea, donde `src/generated` ignora ese directorio y un nombre suelto como `fixtures` ignora cualquier directorio con ese nombre. Las líneas de estado van a stderr, así que la salida del programa o del comando permanece en stdout.

`tyrus dev` es el atajo enfocado en desarrollo para `tyrus watch --run`: acepta solo `--debounce` y `--clear`, recompila después de cambios en `src/` o en `tyrus.json`, detiene el programa anterior antes de iniciar el reemplazo y mantiene el estado del watcher en stderr.

## Comandos de tooling

| Comando | Finalidad |
|---------|-----------|
| `tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formatea archivos fuente. |
| `tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reporta diagnósticos de lint. |
| `tyrus lsp` | Inicia el Language Server por stdio. |
| `tyrus repl` | Inicia la consola interactiva REPL. |

## Aserciones

Las pruebas son funciones marcadas con `@test`. Tres aserciones son nativas: `assert(condition, message?)`, `assertEqual(a, b)` para valores escalares y `assertThrows(fn)`, que falla la prueba cuando `fn` retorna sin lanzar, con `assertThrows(fn, expectedMessage)` comparando también la `string` lanzada.

<!-- @include: ../../.fragments/tooling/cli/assertions.md -->

::: warning `assertThrows` exige un efecto declarado
La función debe declarar lo que lanza y no recibir argumentos. Una función sin cláusula `throws` se rechaza en tiempo de compilación: no habría tipo que capturar, y la aserción pasaría para una función que nunca puede lanzar.
:::

## Convenciones de salida

La salida normal del programa pertenece a stdout. La salida de compilador, linter, fallo de runtime, prompt y progreso pertenece a stderr para que los programas generados sigan siendo amigables con pipes.

::: details Ejemplo de CI
<!-- @include: ../../.fragments/tooling/cli-ci-example.md -->
:::

### Optimización guiada por perfil

El `-O3` adivina qué ramas se toman; un perfil lo sabe. Compilar contra uno deja que el optimizador junte los bloques calientes y aparte los fríos, un camino de error, una rama rara, que es lo único que el código fuente por sí solo no dice.

Son tres pasos, porque un perfil tiene que venir de una ejecución real:

<!-- @include: ../../.fragments/tooling/cli/pgo-workflow.md -->

La ganancia es de layout, así que aparece donde hay ramas que predecir y no donde hay cuentas que hacer: medido en **1,20x** en un bucle de validación con cinco ramas desiguales y caminos de error fríos, y **1,03x** en un bucle aritmético simple. Ambas flags exigen `--release`; un build instrumentado en `-O0` mide código que el optimizador nunca ve.

`llvm-profdata` tiene que venir del mismo toolchain que el driver del compilador, porque el perfil crudo lleva una versión de formato ligada a él. El correcto se encuentra automáticamente; `TYRUS_LLVM_PROFDATA` sobrescribe la elección.
