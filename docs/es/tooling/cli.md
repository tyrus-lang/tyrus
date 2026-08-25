---
title: CLI
description: Interfaz de línea de comandos de tyrus para scaffold, check, build, run, formatter, linter e integración con editor.
---

# CLI

La CLI `tyrus` compila, ejecuta, formatea, analiza y crea scaffolds de proyectos tyrus.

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
| `tyrus new [name] [--target script|cli|api]` | Crea un nuevo proyecto, de forma interactiva cuando falta información. |
| `tyrus --init` | Agrega claves default ausentes en `tyrus.json` preservando valores existentes. |
| `tyrus info` | Imprime metadatos del proyecto. |
| `tyrus check` | Hace parse, type-check y borrow-check sin generar binario nativo. |
| `tyrus build [--release] [--rotate-seal-key] [--pgo-generate\|--pgo-use]` | Compila el proyecto. |
| `tyrus pgo-merge` | Fusiona los perfiles que una ejecución instrumentada escribió en un archivo. |
| `tyrus run [<path>] [--release] [--rotate-seal-key] [-- <args>...]` | Compila y ejecuta `src/main.tyr`, o el archivo especificado como entrada independiente; los argumentos después de `--` se pasan al programa. |
| `tyrus test [--release]` | Ejecuta funciones marcadas para el test harness. |

Pasa una ruta de fuente a `tyrus run` para ejecutar un archivo separado sin cambiar `src/main.tyr`. Esto es útil para experimentos rápidos y ejemplos que contienen statements de nivel superior:

```bash
tyrus run example.tyr
```

Sin una ruta, `tyrus run` sigue compilando y ejecutando `src/main.tyr`.

## Comandos de tooling

| Comando | Finalidad |
|---------|-----------|
| `tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formatea archivos fuente. |
| `tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reporta diagnósticos de lint. |
| `tyrus lsp` | Inicia el Language Server por stdio. |
| `tyrus repl` | Inicia la consola interactiva REPL. |

## Aserciones

Las pruebas son funciones marcadas con `@test`. Tres aserciones son nativas: `assert(condition, message?)`, `assertEqual(a, b)` para valores escalares y `assertThrows(fn)` — que falla la prueba cuando `fn` retorna sin lanzar —, con `assertThrows(fn, expectedMessage)` comparando también la `string` lanzada.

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

El `-O3` adivina qué ramas se toman; un perfil lo sabe. Compilar contra uno deja que el optimizador junte los bloques calientes y aparte los fríos — un camino de error, una rama rara —, que es lo único que el código fuente por sí solo no dice.

Son tres pasos, porque un perfil tiene que venir de una ejecución real:

<!-- @include: ../../.fragments/tooling/cli/pgo-workflow.md -->

La ganancia es de layout, así que aparece donde hay ramas que predecir y no donde hay cuentas que hacer: medido en **1,20x** en un bucle de validación con cinco ramas desiguales y caminos de error fríos, y **1,03x** en un bucle aritmético simple. Ambas flags exigen `--release`; un build instrumentado en `-O0` mide código que el optimizador nunca ve.

`llvm-profdata` tiene que venir del mismo toolchain que el driver del compilador, porque el perfil crudo lleva una versión de formato ligada a él. El correcto se encuentra automáticamente; `TYRUS_LLVM_PROFDATA` sobrescribe la elección.
