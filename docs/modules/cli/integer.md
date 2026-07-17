---
title: integer
description: Read integer input through tyrus:cli.
---

# integer

`integer` reads an integer value and returns `i64`.

```tyrus
import { integer } from "tyrus:cli";

const workers: i64 = integer({
    message: "Worker count?",
    default: 4,
    min: 1,
    max: 64,
});
```

## Signature

```tyrus
integer(options: IntegerOptions): i64
```
