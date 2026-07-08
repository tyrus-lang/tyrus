---
title: Getting Started
description: Install rsts, create a small program, and run it locally.
---

# Getting Started

rsts is a native compiled language with TypeScript-inspired syntax and Rust-inspired safety rules.

## Prerequisites

- Rust and Cargo from `rustup`.
- LLVM 17 and Clang 17.
- The `rsts` CLI built from this repository.

## Build the Compiler

```bash
cargo build --release
```

## Run the Local Install Script

```bash
./scripts/rsts
```

## Create a Project

```bash
rsts new hello-rsts
cd hello-rsts
rsts run
```

## Next Step

Read the [syntax overview](./syntax.md) to see how rsts keeps TypeScript-shaped code while enforcing native safety checks.
