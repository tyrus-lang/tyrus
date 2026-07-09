---
title: input
description: Leia texto por rsts:cli.
---

# input

`input` lê um valor de texto do terminal.

```rsts
import { input } from "rsts:cli";

const name: string = input({
    message: "Project name?",
    pattern: /^[a-z][a-z0-9-]*$/,
    patternMessage: "lowercase, start with a letter",
});
```

## Assinatura

```typescript
input(options: InputOptions): string
```
