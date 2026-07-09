---
title: number
description: Lee entrada numérica de punto flotante mediante rsts:cli.
---

# number

`number` lee un valor de punto flotante y retorna `f64`.

```rsts
import { number } from "rsts:cli";

const ratio: f64 = number({
    message: "Ratio?",
    default: 1.5,
});
```

## Firma

```typescript
number(options: NumberOptions): f64
```
