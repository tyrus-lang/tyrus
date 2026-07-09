---
title: number
description: Read floating-point numeric input through rsts:cli.
---

# number

`number` reads a floating-point value and returns `f64`.

```rsts
import { number } from "rsts:cli";

const ratio: f64 = number({
    message: "Ratio?",
    default: 1.5,
});
```

## Signature

```typescript
number(options: NumberOptions): f64
```
