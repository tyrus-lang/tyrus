---
title: select
description: Read a single choice through rsts:cli.
---

# select

`select` lets the user choose one string from a list.

```rsts
import { select } from "rsts:cli";

const target: string = select({
    message: "Target?",
    choices: ["script", "cli", "api"],
});
```

## Signature

```typescript
select(options: SelectOptions): string
```
