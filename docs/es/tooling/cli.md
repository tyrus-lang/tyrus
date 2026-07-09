---
title: CLI
description: Vista general de la interfaz de línea de comandos de rsts.
---

# CLI

La CLI `rsts` compila, ejecuta, formatea, analiza y crea scaffolds de proyectos rsts.

## Comandos Comunes

```bash
rsts new app
rsts new app --target api
rsts check
rsts run
rsts build
rsts test
rsts fmt
rsts lint
rsts lsp
```

## Comandos de Proyecto

- `rsts new [name] [--target script|cli|api]` crea un nuevo proyecto.
- `rsts --init` agrega claves default ausentes en `rsts.json` preservando valores existentes.
- `rsts info` imprime metadatos del proyecto.
- `rsts check` hace parse, type-check y borrow-check sin generar un binario nativo.
- `rsts build [--release] [--rotate-seal-key]` compila el proyecto.
- `rsts run [--release] [--rotate-seal-key]` compila y ejecuta el proyecto.
- `rsts test [--release]` ejecuta funciones marcadas para el test harness.

## Comandos de Tooling

- `rsts fmt [--check] [--stdout] [--init] [--default] [<path>...]` formatea archivos fuente.
- `rsts lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` reporta diagnósticos de lint.
- `rsts lsp` inicia el Language Server por stdio.

## Convenciones de Salida

La salida normal del programa pertenece a stdout. La salida de compilador, linter, fallo de runtime, prompt y progreso pertenece a stderr para que los programas generados sigan siendo amigables con pipes.
