---
title: CLI
description: Interfaz de línea de comandos de rsts para scaffold, check, build, run, formatter, linter e integración con editor.
---

# CLI

La CLI `rsts` compila, ejecuta, formatea, analiza y crea scaffolds de proyectos rsts.

## Crear un proyecto

```bash
rsts new hello-rsts
cd hello-rsts
rsts run
```

Usa `--target` cuando ya sabes la forma del proyecto.

```bash
rsts new service --target api
rsts new tool --target cli
rsts new script --target script
```

Ejecuta `rsts new` sin información suficiente para usar el flujo interactivo. La CLI pregunta el nombre del proyecto y el target, luego escribe la estructura del proyecto.

::: tip Proyectos API
`rsts new --target api` crea estructura orientada a API y defaults de lint para capas route, controller, service y repository.
:::

## Comandos comunes

```bash
rsts check
rsts run
rsts build
rsts test
rsts fmt
rsts lint
rsts lsp
```

## Comandos de proyecto

| Comando | Finalidad |
|---------|-----------|
| `rsts new [name] [--target script|cli|api]` | Crea un nuevo proyecto, de forma interactiva cuando falta información. |
| `rsts --init` | Agrega claves default ausentes en `rsts.json` preservando valores existentes. |
| `rsts info` | Imprime metadatos del proyecto. |
| `rsts check` | Hace parse, type-check y borrow-check sin generar binario nativo. |
| `rsts build [--release] [--rotate-seal-key]` | Compila el proyecto. |
| `rsts run [--release] [--rotate-seal-key]` | Compila y ejecuta el proyecto. |
| `rsts test [--release]` | Ejecuta funciones marcadas para el test harness. |

## Comandos de tooling

| Comando | Finalidad |
|---------|-----------|
| `rsts fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formatea archivos fuente. |
| `rsts lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reporta diagnósticos de lint. |
| `rsts lsp` | Inicia el Language Server por stdio. |

## Convenciones de salida

La salida normal del programa pertenece a stdout. La salida de compilador, linter, fallo de runtime, prompt y progreso pertenece a stderr para que los programas generados sigan siendo amigables con pipes.

::: details Ejemplo de CI
```bash
rsts check
rsts fmt --check
rsts lint --max-warnings 0
rsts test
```
:::
