---
title: integer
description: Read integer input through rsts:cli.
---

# integer

`integer` reads an integer value and returns `i64`.

```rsts
import { integer } from "rsts:cli";

const workers: i64 = integer({
    message: "Worker count?",
    default: 4,
    min: 1,
    max: 64,
});
```

## Signature

```typescript
integer(options: IntegerOptions): i64
```
