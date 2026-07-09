---
title: integer
description: Lee entrada entera mediante rsts:cli.
---

# integer

`integer` lee un valor entero y retorna `i64`.

```rsts
import { integer } from "rsts:cli";

const workers: i64 = integer({
    message: "Worker count?",
    default: 4,
    min: 1,
    max: 64,
});
```

## Firma

```typescript
integer(options: IntegerOptions): i64
```
