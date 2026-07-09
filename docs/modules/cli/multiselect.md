---
title: multiselect
description: Read multiple choices through rsts:cli.
---

# multiselect

`multiselect` lets the user choose multiple strings from a list.

```rsts
import { multiselect } from "rsts:cli";

const features: string[] = multiselect({
    message: "Features?",
    choices: ["http", "fmt", "lint"],
});
```

## Signature

```typescript
multiselect(options: MultiSelectOptions): string[]
```
