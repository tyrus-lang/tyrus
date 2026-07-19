---
title: Language Server
description: Overview of editor support through the tyrus Language Server.
---

# Language Server

The tyrus Language Server provides shared editor intelligence for VS Code, Neovim, Zed, and IntelliJ/WebStorm integrations.

## Features

- Diagnostics
- Hover
- Completion
- Signature help
- Code actions
- Semantic tokens

## Start the Server

<!-- @include: ../.fragments/tooling/lsp-start-server.md -->

The server communicates over stdio. Editor integrations should launch `tyrus lsp` and rely on shared compiler diagnostics instead of duplicating language rules in each editor client.

## Diagnostics and Fixes

Compiler and linter diagnostics should preserve stable codes, accurate ranges, related information, and concrete help. When the compiler or linter has a deterministic edit, the Language Server should expose it as a code action.
