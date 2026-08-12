---
title: number
description: Leia entrada numérica de ponto flutuante por tyrus:cli.
---

# number

`number` lê um valor de ponto flutuante e retorna `f64`.

```tyrus
import { number } from "tyrus:cli";

const ratio: f64 = number({
    message: "Ratio?",
    default: 1.5,
});
```

## Assinatura

<SignatureBlock>number(options: NumberOptions): f64</SignatureBlock>
