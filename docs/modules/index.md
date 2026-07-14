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
| [`rsts:cli`](./cli/) | Interactive terminal prompt helpers. |
| [`rsts:utils`](./utils/) | Native text helpers such as ANSI styling and FIGlet banners. |
| [`rsts:crypto`](./crypto/) | Cryptographic primitives: digest, HMAC, AES-256-GCM, Argon2, JWT, and secure random. |

## Import Style

```rsts
import { readFileSync } from "rsts:fs";
import { HttpStatus } from "rsts:http";
import { input } from "rsts:cli";
import { styleText } from "rsts:utils";
import { sha256, hmacSha256, cipher, jwt } from "rsts:crypto";
```

`rsts:*` imports are resolved by the compiler. They are not npm packages and they do not require Node.js.

## Runtime Boundary

Native modules should document their public imports, return types, error behavior, and diagnostics before being considered stable. APIs that print terminal UI chrome use stderr so stdout remains reserved for normal program output.
