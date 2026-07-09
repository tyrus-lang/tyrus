---
title: Architecture
description: Compiler pipeline, workspace structure, runtime linkage, and editor architecture.
---

# Architecture

rsts is implemented as a native compiler pipeline. Source code is lexed, parsed, analyzed, checked for ownership, lowered to LLVM IR, linked with the native runtime, and compiled to a platform binary with `clang-17`.

## Compiler Pipeline

```text
source.rsts
    |
    v
Lexer -> Parser -> Type Checker -> Borrow Checker -> Codegen -> clang-17 -> native binary
```

The lexer turns source text into tokens. The parser builds the AST. The type checker resolves scopes, imports, inferred types, assignability, generics, object shapes, and diagnostics. The borrow checker enforces Rust-inspired ownership and borrowing. Codegen emits LLVM IR and calls the native runtime for console I/O, HTTP, filesystem, prompts, validation, and other standard APIs.

## Workspace

```text
rsts/
├── crates/
│   ├── rsts-core
│   ├── rsts-codegen
│   ├── rsts-fmt
│   ├── rsts-lsp
│   └── rsts-runtime
├── editors/
│   ├── vscode
│   ├── neovim
│   ├── zed
│   └── tree-sitter-rsts
├── scripts/
│   ├── rsts
│   ├── code
│   └── editors
└── src/main.rs
```

`rsts-core` owns lexer, parser, AST, semantic analysis, modules and the borrow checker. `rsts-codegen` owns LLVM IR generation. `rsts-runtime` exposes the native ABI linked into generated binaries. `rsts-fmt` formats `.rsts` source files. `rsts-lsp` shares compiler intelligence with editors. Editor integrations should launch `rsts lsp` and avoid duplicating language rules.

## Runtime Linkage

Generated binaries link the canonical static library `target/<profile>/librsts_runtime.a`. After changing `crates/rsts-runtime`, run a workspace build or `cargo build -p rsts-runtime` before compiling generated programs so the static library is refreshed.

## Diagnostics

Diagnostics should use stable codes, precise source ranges, related information, and concrete `help:` messages. The CLI and Language Server use the same semantic analysis so terminal output and editor output stay consistent.

## Examples

Every new language, runtime, library, or tooling feature should have automated tests and an executable example in `../hello-rsts`. Example output should be self-checking by printing the computed value followed by `console.log("assert:", expectedValue);`.
