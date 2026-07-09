---
title: Environment Access
description: Read environment variables through rsts:utils.
---

# Environment Access

Use `env` to read environment variables explicitly.

```rsts
import { env } from "rsts:utils";

const mode: string = env("APP_MODE") ?? "development";
const port: string = env("PORT") ?? "3000";

console.log(mode);
console.log(port);
```

::: tip Prefer explicit defaults
Environment variables are external boundaries. Use `??` to make fallback behavior visible.
:::
