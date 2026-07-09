---
title: number
description: Leia entrada numérica de ponto flutuante por rsts:cli.
---

# number

`number` lê um valor de ponto flutuante e retorna `f64`.

```rsts
import { number } from "rsts:cli";

const ratio: f64 = number({
    message: "Ratio?",
    default: 1.5,
});
```

## Assinatura

```typescript
number(options: NumberOptions): f64
```
