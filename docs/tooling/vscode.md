---
title: VS Code
description: tyrus editing experience in VS Code with diagnostics, completion, hover, inlay hints, semantic tokens, and Quick Fixes.
---

# VS Code

The VS Code extension is a client for the shared `tyrus lsp` server. It should feel like a native language experience while keeping semantic rules in the compiler and Language Server.

## Install and Open

Build or install the extension from `editors/vscode`, then open a project that contains `.tyr` files.

```bash
cd editors/vscode
npm run package
code --install-extension tyrus-language-support-*.vsix
```

The extension automatically selects itself as the default formatter for `.tyr` files and enables format on save. These defaults do not add entries to `settings.json`, and explicit user or workspace settings take precedence. Open Settings with `Ctrl+,` and search for `tyrus`, or search for `@ext:tyrus.tyr-language-support` to show only the extension settings.

The tyrus logo identifies the extension in the Extensions view, and `.tyr` files expose the tyrus language icon in the Explorer. A third-party file icon theme may intentionally replace language-contributed icons with its own artwork.

::: tip Shared intelligence
VS Code, Neovim, Zed, and IntelliJ/WebStorm should receive the same diagnostics and code intelligence from `tyrus lsp`.
:::

## Diagnostics

Compiler and linter diagnostics appear as squiggles in the editor and in the Problems panel. By default, the extension also adds a translucent full-line background: red for errors and yellow for warnings. The squiggle and its precise source range remain visible.

Set `tyrus.diagnostics.highlightWholeLine` to `false` in `settings.json` to disable the full-line background without changing diagnostics. Alternatively, press `Ctrl+,`, search for `tyrus`, find **Tyrus › Diagnostics: Highlight Whole Line**, and clear the checkbox.

```tyrus
const maxUsers: u32 = "100"; // [!code error]
let retries: i32 = 3; // [!code warning]
console.log(retries); // 3
```

Expected editor feedback:

| Source | Severity | Example |
|--------|----------|---------|
| Compiler | Error | `expected i32, found string` |
| Linter | Warning | `retries is never reassigned` |
| Formatter/lint config schema | Error or warning | Unknown or invalid `tyrus-fmt.json` and `tyrus-lint.json` keys. |

## Completion

Completion includes local symbols, imported symbols, native module exports, keywords, primitive types, validator decorators, object fields, and members for arrays, strings, `RegExp`, `HttpRouter`, `HttpStatus`, and `HttpError`.

```tyrus
import { HttpStatus } from "tyrus:http";

reply.status(HttpStatus.); // [!code focus]
```

## Hover and Signature Help

Hover shows inferred types, native import signatures, interface fields, validator documentation, and diagnostics. Signature help shows parameter names and the active argument while filling a call.

```tyrus
import { readFileSync } from "tyrus:fs";

const contents = readFileSync("README.md", "utf8");
```

::: details Example hover
```text
readFileSync: (path: string, encoding: string) => string
```
:::

## Inlay Hints

The Language Server provides parameter-name inlay hints and inferred-type hints.

```tyrus
const names = ["Ada", "Grace"];
sendEmail("ada@example.com", "Welcome");
```

Expected hints:

```text
const names: string[] = ["Ada", "Grace"];
sendEmail(to: "ada@example.com", subject: "Welcome");
```

## Quick Fixes

Quick Fixes are available when the edit is deterministic.

```diff
- let retries: i32 = 3;
+ const retries: i32 = 3;
```

Examples include importing a missing symbol, removing unused imports, and applying `prefer-const`.

## Semantic Highlighting

Semantic tokens improve coloring for symbols, primitive types, native types, interfaces, type aliases, keywords, literal keywords, and words reserved for future language features.

::: warning Highlighting is not semantic validation
Syntax colors help readability, but compiler and linter diagnostics are the source of truth for correctness.
:::
