---
title: Running Tests
description: Discovery, command-line options, and the report.
---

# Running Tests

## Discovery

A test file is any file whose name ends in `.test.tyr`, wherever it is in the project. `__tests__/` is the conventional folder for them, but not a required one: a test can also sit next to the code it covers. `tyrus test` finds every test file, skipping `target/`, `node_modules/` and hidden directories, compiles each one into its own binary and runs it in its own process, so a file that crashes does not stop the others, and a run with more than one file ends with a combined summary. Pass a file to run only that file, or a directory to run the test files under it.

A file that is not a test file cannot use `tyrus:test`: `tyrus build` and `tyrus run` reject such a program, so the test runner never reaches a production binary. `@test` is not a way to declare tests and is reported as an error that points to `*.test.tyr` files.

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
