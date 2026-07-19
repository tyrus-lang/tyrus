---
title: CLI
description: Interfaz de línea de comandos de tyrus para scaffold, check, build, run, formatter, linter e integración con editor.
---

# CLI

La CLI `tyrus` compila, ejecuta, formatea, analiza y crea scaffolds de proyectos tyrus.

## Crear un proyecto

```bash
tyrus new hello-tyrus
cd hello-tyrus
tyrus run
```

Usa `--target` cuando ya sabes la forma del proyecto.

```bash
tyrus new service --target api
tyrus new tool --target cli
tyrus new script --target script
```

Ejecuta `tyrus new` sin información suficiente para usar el flujo interactivo. La CLI pregunta el nombre del proyecto y el target, luego escribe la estructura del proyecto.

::: tip Proyectos API
`tyrus new --target api` crea estructura orientada a API y defaults de lint para capas route, controller, service y repository.
:::

## Comandos comunes

```bash
tyrus check
tyrus run
tyrus build
tyrus test
tyrus fmt
tyrus lint
tyrus lsp
```

## Comandos de proyecto

| Comando | Finalidad |
|---------|-----------|
| `tyrus new [name] [--target script|cli|api]` | Crea un nuevo proyecto, de forma interactiva cuando falta información. |
| `tyrus --init` | Agrega claves default ausentes en `tyrus.json` preservando valores existentes. |
| `tyrus info` | Imprime metadatos del proyecto. |
| `tyrus check` | Hace parse, type-check y borrow-check sin generar binario nativo. |
| `tyrus build [--release] [--rotate-seal-key]` | Compila el proyecto. |
| `tyrus run [--release] [--rotate-seal-key] [-- <args>...]` | Compila y ejecuta el proyecto; los argumentos después de `--` se pasan al programa. |
| `tyrus test [--release]` | Ejecuta funciones marcadas para el test harness. |

## Comandos de tooling

| Comando | Finalidad |
|---------|-----------|
| `tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formatea archivos fuente. |
| `tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reporta diagnósticos de lint. |
| `tyrus lsp` | Inicia el Language Server por stdio. |

## Aserciones

Las pruebas son funciones marcadas con `@test`. Tres aserciones son nativas: `assert(condition, message?)`, `assertEqual(a, b)` para valores escalares y `assertThrows(fn)` — que falla la prueba cuando `fn` retorna sin lanzar —, con `assertThrows(fn, expectedMessage)` comparando también la `string` lanzada.

<!-- @include: ../../.fragments/tooling/cli/assertions.md -->

::: warning `assertThrows` exige un efecto declarado
La función debe declarar lo que lanza y no recibir argumentos. Una función sin cláusula `throws` se rechaza en tiempo de compilación: no habría tipo que capturar, y la aserción pasaría para una función que nunca puede lanzar.
:::

## Convenciones de salida

La salida normal del programa pertenece a stdout. La salida de compilador, linter, fallo de runtime, prompt y progreso pertenece a stderr para que los programas generados sigan siendo amigables con pipes.

::: details Ejemplo de CI
```bash
tyrus check
tyrus fmt --check
tyrus lint --max-warnings 0
tyrus test
```
:::
