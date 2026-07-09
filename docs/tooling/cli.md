---
title: CLI
description: Overview of the rsts command line interface.
---

# CLI

The `rsts` CLI builds, runs, formats, analyzes, and scaffolds rsts projects.

## Common Commands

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

## Project Commands

- `rsts new [name] [--target script|cli|api]` creates a new project.
- `rsts --init` adds missing default keys to `rsts.json` while keeping existing values.
- `rsts info` prints project metadata.
- `rsts check` parses, type-checks, and borrow-checks without generating a native binary.
- `rsts build [--release] [--rotate-seal-key]` compiles the project.
- `rsts run [--release] [--rotate-seal-key]` compiles and runs the project.
- `rsts test [--release]` runs functions marked for the test harness.

## Tooling Commands

- `rsts fmt [--check] [--stdout] [--init] [--default] [<path>...]` formats source files.
- `rsts lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` reports lint diagnostics.
- `rsts lsp` starts the Language Server over stdio.

## Output Conventions

Normal program output belongs on stdout. Compiler, linter, runtime failure, prompt, and progress output belongs on stderr so generated programs remain pipe-friendly.
