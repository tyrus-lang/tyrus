---
title: CLI
description: tyrus command line interface for scaffolding, checking, building, running, formatting, linting, and editor integration.
---

# CLI

The `tyrus` CLI builds, runs, formats, analyzes, and scaffolds tyrus projects.

## Create a Project

```bash
tyrus new hello-tyrus
cd hello-tyrus
tyrus run
```

Use `--target` when you already know the project shape.

```bash
tyrus new service --target api
tyrus new tool --target cli
tyrus new script --target script
```

Run `tyrus new` without enough information to use the interactive flow. The CLI asks for the project name and target, then writes the project structure.

::: tip API projects
`tyrus new --target api` creates API-oriented structure and lint defaults for route, controller, service, and repository layers.
:::

## Common Commands

```bash
tyrus check
tyrus run
tyrus build
tyrus test
tyrus fmt
tyrus lint
tyrus lsp
```

## Project Commands

| Command | Purpose |
|---------|---------|
| `tyrus new [name] [--target script|cli|api]` | Creates a new project, interactively when required information is missing. |
| `tyrus --init` | Adds missing default keys to `tyrus.json` while keeping existing values. |
| `tyrus info` | Prints project metadata. |
| `tyrus check` | Parses, type-checks, and borrow-checks without generating a native binary. |
| `tyrus build [--release] [--rotate-seal-key]` | Compiles the project. |
| `tyrus run [--release] [--rotate-seal-key] [-- <args>...]` | Compiles and runs the project; arguments after `--` are passed to the program. |
| `tyrus test [--release]` | Runs functions marked for the test harness. |

## Tooling Commands

| Command | Purpose |
|---------|---------|
| `tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formats source files. |
| `tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reports lint diagnostics. |
| `tyrus lsp` | Starts the Language Server over stdio. |

## Assertions

Tests are functions marked `@test`. Three assertions are built in: `assert(condition, message?)`, `assertEqual(a, b)` for scalar values, and `assertThrows(fn)` — which fails the test when `fn` returns without throwing — with `assertThrows(fn, expectedMessage)` also comparing the thrown `string`.

<!-- @include: ../.fragments/tooling/cli/assertions.md -->

::: warning `assertThrows` requires a declared effect
The function must declare what it throws and take no arguments. A function without a `throws` clause is rejected at compile time: there would be no type to catch, and the assertion would pass for a function that can never throw.
:::

## Output Conventions

Normal program output belongs on stdout. Compiler, linter, runtime failure, prompt, and progress output belongs on stderr so generated programs remain pipe-friendly.

::: details CI example
```bash
tyrus check
tyrus fmt --check
tyrus lint --max-warnings 0
tyrus test
```
:::
