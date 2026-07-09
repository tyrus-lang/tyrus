---
title: CLI
description: rsts command line interface for scaffolding, checking, building, running, formatting, linting, and editor integration.
---

# CLI

The `rsts` CLI builds, runs, formats, analyzes, and scaffolds rsts projects.

## Create a Project

```bash
rsts new hello-rsts
cd hello-rsts
rsts run
```

Use `--target` when you already know the project shape.

```bash
rsts new service --target api
rsts new tool --target cli
rsts new script --target script
```

Run `rsts new` without enough information to use the interactive flow. The CLI asks for the project name and target, then writes the project structure.

::: tip API projects
`rsts new --target api` creates API-oriented structure and lint defaults for route, controller, service, and repository layers.
:::

## Common Commands

```bash
rsts check
rsts run
rsts build
rsts test
rsts fmt
rsts lint
rsts lsp
```

## Project Commands

| Command | Purpose |
|---------|---------|
| `rsts new [name] [--target script|cli|api]` | Creates a new project, interactively when required information is missing. |
| `rsts --init` | Adds missing default keys to `rsts.json` while keeping existing values. |
| `rsts info` | Prints project metadata. |
| `rsts check` | Parses, type-checks, and borrow-checks without generating a native binary. |
| `rsts build [--release] [--rotate-seal-key]` | Compiles the project. |
| `rsts run [--release] [--rotate-seal-key]` | Compiles and runs the project. |
| `rsts test [--release]` | Runs functions marked for the test harness. |

## Tooling Commands

| Command | Purpose |
|---------|---------|
| `rsts fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formats source files. |
| `rsts lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reports lint diagnostics. |
| `rsts lsp` | Starts the Language Server over stdio. |

## Output Conventions

Normal program output belongs on stdout. Compiler, linter, runtime failure, prompt, and progress output belongs on stderr so generated programs remain pipe-friendly.

::: details CI example
```bash
rsts check
rsts fmt --check
rsts lint --max-warnings 0
rsts test
```
:::
