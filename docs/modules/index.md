---
title: Native Modules
description: Runtime APIs exposed through stable rsts:* import paths.
---

# Native Modules

Native modules expose runtime functionality through stable `rsts:*` import paths. They keep the source-level API TypeScript-like while the implementation is backed by Rust and linked into native binaries.

## Available Modules

| Module | Purpose |
|--------|---------|
| [`rsts:fs`](./fs/) | Synchronous file reads and writes for native programs. |
| [`rsts:http`](./http/) | HTTP server, route, response, status, and API-oriented helpers. |
| [`rsts:cli`](./cli/) | Terminal prompts, styling, spinners, and CLI presentation helpers. |
| [`rsts:utils`](./utils/) | Small runtime utilities such as environment access. |

## Import Style

```typescript
import { readFileSync } from "rsts:fs";
import { HttpStatus } from "rsts:http";
import { prompt } from "rsts:cli";
import { env } from "rsts:utils";
```

`rsts:*` imports are resolved by the compiler. They are not npm packages and they do not require Node.js.

## Runtime Boundary

Native modules should document their public imports, return types, error behavior, and diagnostics before being considered stable. APIs that print terminal UI chrome use stderr so stdout remains reserved for normal program output.
