---
title: Errors and Diagnostics
description: How rsts reports compiler, linter, runtime, and editor diagnostics.
---

# Errors and Diagnostics

rsts diagnostics use stable codes, precise source ranges, and actionable help where possible.

## Compiler Diagnostics

Compiler diagnostics are emitted by shared semantic analysis used by both the CLI and the Language Server.

Compiler errors should point at the source token, expression, declaration, or initializer that caused the problem. When there is an objective fix, diagnostics should include actionable help and the Language Server should expose a matching quick fix.

## Linter Diagnostics

The linter reports style and architecture issues separately from compiler errors.

```bash
rsts lint
rsts lint --fix
rsts lint --format json
```

## Runtime Failures

Generated programs write runtime failures to stderr and exit with a non-zero status.

Runtime failures include inserted safety checks such as arithmetic overflow, division by zero, invalid narrowing, invalid `null` unwrap, and validation failures. Normal program output remains on stdout.

## Editor Diagnostics

Editor diagnostics come from the Language Server. VS Code, Neovim, Zed, and IntelliJ/WebStorm integrations should share the same compiler and linter intelligence instead of duplicating language rules per editor.
