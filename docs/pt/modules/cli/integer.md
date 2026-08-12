---
title: integer
description: Leia entrada inteira por tyrus:cli.
---

# integer

`integer` lê um valor inteiro e retorna `i64`.

```tyrus
import { integer } from "tyrus:cli";

const workers: i64 = integer({
    message: "Worker count?",
    default: 4,
    min: 1,
    max: 64,
});
```

## Assinatura

<SignatureBlock>integer(options: IntegerOptions): i64</SignatureBlock>
