---
title: integer
description: Leia entrada inteira por rsts:cli.
---

# integer

`integer` lê um valor inteiro e retorna `i64`.

```rsts
import { integer } from "rsts:cli";

const workers: i64 = integer({
    message: "Worker count?",
    default: 4,
    min: 1,
    max: 64,
});
```

## Assinatura

```typescript
integer(options: IntegerOptions): i64
```
