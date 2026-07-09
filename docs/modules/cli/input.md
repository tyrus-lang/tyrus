---
title: input
description: Read text input through rsts:cli.
---

# input

`input` reads a text value from the terminal.

```rsts
import { input } from "rsts:cli";

const name: string = input({
    message: "Project name?",
    pattern: /^[a-z][a-z0-9-]*$/,
    patternMessage: "lowercase, start with a letter",
});
```

## Signature

```typescript
input(options: InputOptions): string
```
