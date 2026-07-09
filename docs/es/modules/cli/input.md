---
title: input
description: Lee texto mediante rsts:cli.
---

# input

`input` lee un valor de texto desde el terminal.

```rsts
import { input } from "rsts:cli";

const name: string = input({
    message: "Project name?",
    pattern: /^[a-z][a-z0-9-]*$/,
    patternMessage: "lowercase, start with a letter",
});
```

## Firma

```typescript
input(options: InputOptions): string
```
