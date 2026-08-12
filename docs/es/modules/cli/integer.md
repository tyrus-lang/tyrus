---
title: integer
description: Lee entrada entera mediante tyrus:cli.
---

# integer

`integer` lee un valor entero y retorna `i64`.

```tyrus
import { integer } from "tyrus:cli";

const workers: i64 = integer({
    message: "Worker count?",
    default: 4,
    min: 1,
    max: 64,
});
```

## Firma

<SignatureBlock>integer(options: IntegerOptions): i64</SignatureBlock>
