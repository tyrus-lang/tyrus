---
title: multiselect
description: Lee múltiples elecciones mediante rsts:cli.
---

# multiselect

`multiselect` permite elegir múltiples strings de una lista.

```rsts
import { multiselect } from "rsts:cli";

const features: string[] = multiselect({
    message: "Features?",
    choices: ["http", "fmt", "lint"],
});
```

## Firma

```typescript
multiselect(options: MultiSelectOptions): string[]
```
