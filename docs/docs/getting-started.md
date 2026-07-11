---
title: Getting Started
description: Install rsts, create a small program, and run it locally.
---

# Getting Started

rsts is a native compiled language with TypeScript-like syntax and Rust-inspired safety rules. The current documentation describes the repository build and local CLI workflow for v0.1.0.

## Prerequisites

- Rust and Cargo from `rustup`.
- LLVM 17 and Clang 17.
- The `rsts` CLI built from this repository.

## Build the Compiler

```bash
cargo build --release
```

This builds the repository packages. After runtime changes, prefer a workspace build so the static runtime library is regenerated.

## Run the Local Install Script

```bash
./scripts/rsts
```

The install script builds the compiler, runtime, and Language Server, then installs the CLI entry point used by local examples.

## Create a Project

```bash
rsts new hello-rsts
cd hello-rsts
rsts run
```

`rsts new` can also receive a target explicitly:

```bash
rsts new hello-api --target api
```

Supported targets are `script`, `cli`, and `api`. The generated project includes `rsts.json`, formatter configuration, lint configuration, and source files for the selected target.

## First Program

Edit the required `src/main.rsts` file:

```rsts
function add(left: i32, right: i32): i32 {
    return left + right;
}

const main = (): void => {
    console.log(add(20, 22));
    console.log("assert:", 42);
};
```

Run it with:

```bash
rsts run
```

The first line prints the computed value and the second line prints the expected value for quick visual verification.

## Next Step

Read the [syntax overview](./syntax.md) to see how rsts keeps TypeScript-shaped code while enforcing native safety checks.
