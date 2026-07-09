---
title: multiselect
description: Leia múltiplas escolhas por rsts:cli.
---

# multiselect

`multiselect` permite escolher múltiplas strings de uma lista.

```rsts
import { multiselect } from "rsts:cli";

const features: string[] = multiselect({
    message: "Features?",
    choices: ["http", "fmt", "lint"],
});
```

## Assinatura

```typescript
multiselect(options: MultiSelectOptions): string[]
```
