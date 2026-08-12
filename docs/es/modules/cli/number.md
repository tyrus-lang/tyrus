---
title: number
description: Lee entrada numérica de punto flotante mediante tyrus:cli.
---

# number

`number` lee un valor de punto flotante y retorna `f64`.

```tyrus
import { number } from "tyrus:cli";

const ratio: f64 = number({
    message: "Ratio?",
    default: 1.5,
});
```

## Firma

<SignatureBlock>number(options: NumberOptions): f64</SignatureBlock>
