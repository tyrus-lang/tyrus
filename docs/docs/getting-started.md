---
title: Getting Started
description: Install tyrus, create a small program, and run it locally.
---

# Getting Started

tyrus is a native compiled language with concise syntax and strict safety rules. This documentation describes the repository build and local CLI workflow for v0.1.0.

## Prerequisites

- LLVM 22 and Clang 22.
- The `tyrus` CLI built from this repository.

## Build and Install the Compiler

<!-- @include: ../.fragments/docs/install-script.md -->

The script builds the compiler, runtime, and Language Server, then installs the CLI entry point used by local examples.

## Create a Project

<!-- @include: ../.fragments/docs/create-project.md -->

`tyrus new` can also receive a target explicitly:

<!-- @include: ../.fragments/docs/target-api.md -->

Supported targets are `script`, `cli`, and `api`. The generated project includes `tyrus.json`, formatter configuration, lint configuration, and source files for the selected target.

## First Program

Edit the required `src/main.tyr` file:

<!-- @include: ../.fragments/docs/first-program.md -->

Run it with:

<!-- @include: ../.fragments/docs/run.md -->

The first line prints the computed value and the second line prints the expected value for quick visual verification.

## Next Step

Read the [syntax overview](./syntax.md) to see how tyrus combines concise syntax with native safety checks.
