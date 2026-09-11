---
title: Running Tests
description: Discovery, command-line options, and the report.
---

# Running Tests

## Discovery

`tyrus test` runs `src/main.tyr` and every `*.test.tyr` file under `src/` and `tests/`. Each file is compiled into its own binary and runs in its own process, so a file that crashes does not stop the others, and a run with more than one file ends with a combined summary. When test files exist and `src/main.tyr` declares no tests, it is left out. Pass a path to run a single file.

## Options

- `--filter <text>` keeps only the tests whose full `suite > name` path contains `<text>`.
- `--bail` stops at the first failure.
- `--ci` turns color off, implies `--bail`, and refuses a file that focuses tests with `.only`.
- `--color` accepts `auto` (the default, based on the terminal and `NO_COLOR`), `always` or `never`.
- `--release` builds the tests with optimizations.

<!-- @include: ../../.fragments/tooling/cli/test-options.md -->

## Report

Each file prints one line per test, indented under its suites, followed by a summary. A failed test prints its message under its name, and the process exits with status 1 when any test fails.

<!-- @include: ../../.fragments/tooling/cli/test-report.md -->
