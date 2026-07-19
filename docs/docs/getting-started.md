---
title: Getting Started
description: Install tyrus, create a small program, and run it locally.
---

# Getting Started

tyrus is a native compiled language with TypeScript-like syntax and Rust-inspired safety rules. The current documentation describes the repository build and local CLI workflow for v0.1.0.

## Prerequisites

- Rust and Cargo from `rustup`.
- LLVM 17 and Clang 17.
- The `tyrus` CLI built from this repository.

## Build the Compiler

<!-- @include: ../.fragments/docs/cargo-build.md -->

This builds the repository packages. After runtime changes, prefer a workspace build so the static runtime library is regenerated.

## Run the Local Install Script

<!-- @include: ../.fragments/docs/install-script.md -->

The install script builds the compiler, runtime, and Language Server, then installs the CLI entry point used by local examples.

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

Read the [syntax overview](./syntax.md) to see how tyrus keeps TypeScript-shaped code while enforcing native safety checks.
