---
title: Native Modules
description: Runtime APIs exposed through stable tyrus:* import paths.
---

# Native Modules

Native modules expose runtime functionality through stable `tyrus:*` import paths. They keep the source-level API TypeScript-like while the implementation is backed by Rust and linked into native binaries. Every module is part of the standard distribution — no package manager, no npm install, no external runtime.

## Available Modules

| Module | Purpose |
|--------|---------|
| [`tyrus:fs`](./fs/) | Synchronous file reads and writes for native programs. |
| [`tyrus:http`](./http/) | HTTP server, route, response, status, and API-oriented helpers. |
| [`tyrus:cli`](./cli/) | Interactive terminal prompt helpers. |
| [`tyrus:utils`](./utils/) | Native text helpers such as ANSI styling and FIGlet banners. |
| [`tyrus:crypto`](./crypto/) | Cryptographic primitives: digest, HMAC, AES-256-GCM, Argon2, JWT, and secure random. |
| [`tyrus:tasks`](./tasks/) | Cooperative async task management: cancellation and timed suspension. |

## Import Style

```tyrus
import { readFileSync } from "tyrus:fs";
import { HttpStatus } from "tyrus:http";
import { input } from "tyrus:cli";
import { styleText } from "tyrus:utils";
import { digest, hmac, cipher, jwt } from "tyrus:crypto";
import { cancel, sleep } from "tyrus:tasks";
```

`tyrus:*` imports are resolved by the compiler. They are not npm packages and they do not require Node.js.

## Using Modules Together

Native modules compose naturally. A typical CLI project might read config from the filesystem, prompt for input, and apply styles:

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";
import { input, confirm } from "tyrus:cli";
import { styleText } from "tyrus:utils";

const name: string = input({ message: "Project name?" });
const proceed: boolean = confirm({ message: `Create "${name}"?` });

if (proceed) {
    writeFileSync(`${name}/main.tyr`, `console.log("hello from ${name}");`, "utf8");
    console.log(styleText("green", `Created ${name}`)); // "\x1b[32mCreated project\x1b[0m"
}
```

## Runtime Boundary

Native modules should document their public imports, return types, error behavior, and diagnostics before being considered stable. APIs that print terminal UI chrome use stderr so stdout remains reserved for normal program output.
