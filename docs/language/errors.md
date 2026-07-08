---
title: Errors and Diagnostics
description: How rsts reports compiler, linter, runtime, and editor diagnostics.
---

# Errors and Diagnostics

rsts diagnostics use stable codes, precise source ranges, and actionable help where possible.

## Compiler Diagnostics

Compiler diagnostics are emitted by shared semantic analysis used by both the CLI and the Language Server.

## Linter Diagnostics

The linter reports style and architecture issues separately from compiler errors.

## Runtime Failures

Generated programs write runtime failures to stderr and exit with a non-zero status.
