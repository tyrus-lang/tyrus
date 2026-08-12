---
title: integer
description: Lee entrada entera mediante tyrus:cli.
---

# integer

`integer` lee un valor entero y retorna `i64`.

<SignatureBlock>integer(options: IntegerOptions): i64</SignatureBlock>


```tyrus
import { integer } from "tyrus:cli";

const workers: i64 = integer({
    message: "Worker count?",
    default: 4,
    min: 1,
    max: 64,
});
```
