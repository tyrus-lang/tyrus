---
title: rsts:utils
description: Native utility helpers exposed by rsts.
---

# rsts:utils

`rsts:utils` groups small native helpers that are useful across applications without depending on Node.js.

## Imports

```typescript
import { env } from "rsts:utils";
```

## Environment Access

See [Environment Access](./env.md) for the focused reference.

Use `env` for explicit environment variable reads.

```typescript
import { env } from "rsts:utils";

const mode: string = env("APP_MODE") ?? "development";
console.log(mode);
```

## Runtime Boundary

Utility APIs should keep TypeScript-like syntax at the source level while delegating work to Rust-backed runtime code. APIs that can fail should document their error behavior before being treated as stable.
