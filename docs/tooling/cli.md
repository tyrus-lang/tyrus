---
title: CLI
description: tyrus command line interface for scaffolding, checking, building, running, formatting, linting, and editor integration.
---

# CLI

The `tyrus` CLI builds, runs, formats, analyzes, and scaffolds tyrus projects.

## Create a Project

<!-- @include: ../.fragments/tooling/cli-create-project.md -->

Use `--target` when you already know the project shape.

<!-- @include: ../.fragments/tooling/cli-target-flags.md -->

Run `tyrus new` without enough information to use the interactive flow. The CLI asks for the project name and target, then writes the project structure.

::: tip API projects
`tyrus new --target api` creates API-oriented structure and lint defaults for route, controller, service, and repository layers.
:::

## Common Commands

<!-- @include: ../.fragments/tooling/cli-common-commands.md -->

## Project Commands

| Command | Purpose |
|---------|---------|
| `tyrus new [name] [--target script|cli|api]` | Creates a new project, interactively when required information is missing. |
| `tyrus --init` | Adds missing default keys to `tyrus.json` while keeping existing values. |
| `tyrus info` | Prints project metadata. |
| `tyrus check` | Parses, type-checks, and borrow-checks without generating a native binary. |
| `tyrus build [--release] [--rotate-seal-key]` | Compiles the project. |
| `tyrus run [<path>] [--release] [--rotate-seal-key] [-- <args>...]` | Compiles and runs `src/main.tyr`, or the specified file as a standalone entry; arguments after `--` are passed to the program. |
| `tyrus test [--release]` | Runs functions marked for the test harness. |

Pass a source path to `tyrus run` to execute a separate file without changing `src/main.tyr`. This is useful for quick experiments and examples that contain top-level statements:

```bash
tyrus run example.tyr
```

Without a path, `tyrus run` continues to compile and execute `src/main.tyr`.

## Tooling Commands

| Command | Purpose |
|---------|---------|
| `tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formats source files. |
| `tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reports lint diagnostics. |
| `tyrus lsp` | Starts the Language Server over stdio. |
| `tyrus repl` | Starts the interactive REPL console. |

## Assertions

Tests are functions marked `@test`. Three assertions are built in: `assert(condition, message?)`, `assertEqual(a, b)` for scalar values, and `assertThrows(fn)` — which fails the test when `fn` returns without throwing — with `assertThrows(fn, expectedMessage)` also comparing the thrown `string`.

<!-- @include: ../.fragments/tooling/cli/assertions.md -->

::: warning `assertThrows` requires a declared effect
The function must declare what it throws and take no arguments. A function without a `throws` clause is rejected at compile time: there would be no type to catch, and the assertion would pass for a function that can never throw.
:::

## Output Conventions

Normal program output belongs on stdout. Compiler, linter, runtime failure, prompt, and progress output belongs on stderr so generated programs remain pipe-friendly.

::: details CI example
<!-- @include: ../.fragments/tooling/cli-ci-example.md -->
:::
