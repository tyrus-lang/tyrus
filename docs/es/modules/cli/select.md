---
title: select
description: Lee una elección única mediante tyrus:cli.
---

# select

`select` permite elegir una string de una lista.

<SignatureBlock>select(options: SelectOptions): string</SignatureBlock>


```tyrus
import { select } from "tyrus:cli";

const target: string = select({
    message: "Target?",
    choices: ["script", "cli", "api"],
});
```
