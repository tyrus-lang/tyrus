---
title: number
description: Read floating-point numeric input through tyrus:cli.
---

# number

`number` reads a floating-point value and returns `f64`.

<SignatureBlock>number(options: NumberOptions): f64</SignatureBlock>


```tyrus
import { number } from "tyrus:cli";

const ratio: f64 = number({
    message: "Ratio?",
    default: 1.5,
});
```
