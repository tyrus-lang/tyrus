---
title: CLI
description: tyrus command line interface for scaffolding, checking, building, running, formatting, linting, and editor integration.
---

# CLI

The Tyrus CLI builds, runs, formats, analyzes, and scaffolds Tyrus projects.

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
| `tyrus new [name] [--target script\|cli\|api]` | Creates a new project, interactively when required information is missing. |
| `tyrus --init` | Adds missing default keys to `tyrus.json` while keeping existing values. |
| `tyrus info` | Prints project metadata. |
| `tyrus check` | Parses, type-checks, and borrow-checks without generating a native binary. |
| `tyrus build [--release] [--rotate-seal-key] [--pgo-generate\|--pgo-use]` | Compiles the project. |
| `tyrus pgo-merge` | Fuses the profiles an instrumented run wrote into one file. |
| `tyrus run [<path>] [--release] [--rotate-seal-key] [-- <args>...]` | Compiles and runs `src/main.tyr`, or the specified file as a standalone entry; arguments after `--` are passed to the program. |
| `tyrus test [--release]` | Runs functions marked for the test harness. |
| `tyrus watch [--run\|--test\|--command <cmd>] [--debounce <ms>] [--clear]` | Builds again whenever a `.tyr` file or `tyrus.json` changes; `--run` starts the program after each successful build, `--test` runs the tests, and `--command` runs a shell command instead. |
| `tyrus dev [--debounce <ms>] [--clear]` | Rebuilds and restarts the project after every source change using the same watcher and graceful process replacement as `tyrus watch --run`. |

Pass a source path to `tyrus run` to execute a separate file without changing `src/main.tyr`. This is useful for quick experiments and examples that contain top-level statements:

<!-- @include: ../.fragments/tooling/cli/project-commands.md -->

Without a path, `tyrus run` continues to compile and execute `src/main.tyr`.

`tyrus watch` observes `src/` (and `tests/` with `--test`) and waits `--debounce` milliseconds, 300 by default, so a save that touches several files starts one cycle. A failed build prints its diagnostics and keeps watching. With `--run`, the program from the previous cycle is stopped before the next build, so a server releases its port. `target/` and `.git` are always ignored; list further paths in a `.tyrusignore` file at the project root, one per line, where `src/generated` ignores that directory and a bare name such as `fixtures` ignores any directory with that name. Status lines go to stderr, so the output of the program or command stays on stdout.

`tyrus dev` is the focused development shortcut for `tyrus watch --run`: it accepts only `--debounce` and `--clear`, rebuilds after changes under `src/` or `tyrus.json`, stops the previous program before starting the replacement, and keeps watcher status on stderr.

## Tooling Commands

| Command | Purpose |
|---------|---------|
| `tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formats source files. |
| `tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reports lint diagnostics. |
| `tyrus lsp` | Starts the Language Server over stdio. |
| `tyrus repl` | Starts the interactive REPL console. |

## Assertions

Tests are functions marked `@test`. Three assertions are built in: `assert(condition, message?)`, `assertEqual(a, b)` for scalar values, and `assertThrows(fn)`, which fails the test when `fn` returns without throwing, with `assertThrows(fn, expectedMessage)` also comparing the thrown `string`.

<!-- @include: ../.fragments/tooling/cli/assertions.md -->

::: warning `assertThrows` requires a declared effect
The function must declare what it throws and take no arguments. A function without a `throws` clause is rejected at compile time: there would be no type to catch, and the assertion would pass for a function that can never throw.
:::

## Output Conventions

Normal program output belongs on stdout. Compiler, linter, runtime failure, prompt, and progress output belongs on stderr so generated programs remain pipe-friendly.

::: details CI example
<!-- @include: ../.fragments/tooling/cli-ci-example.md -->
:::

### Profile-guided optimization

`-O3` guesses which branches are taken; a profile knows. Building against one lets the optimizer put hot blocks together and move cold ones, an error path, a rarely taken branch, out of the way, which is the one thing the source alone cannot say.

It is three steps, because a profile has to come from a real run:

<!-- @include: ../.fragments/tooling/cli/pgo-workflow.md -->

The gain is layout, so it shows up where there are branches to predict and not where there is arithmetic to do: measured at **1.20x** on a validation loop with five skewed branches and cold error paths, and **1.03x** on a plain arithmetic loop. Both flags require `--release`; an instrumented `-O0` build profiles code the optimizer never sees.

`llvm-profdata` has to come from the same toolchain as the compiler driver, because the raw profile carries a format version tied to it. The right one is found automatically; `TYRUS_LLVM_PROFDATA` overrides the choice.
