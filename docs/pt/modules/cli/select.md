---
title: select
description: Leia uma escolha única por tyrus:cli.
---

# select

`select` permite escolher uma string de uma lista.

<SignatureBlock>select(options: SelectOptions): string</SignatureBlock>


```tyrus
import { select } from "tyrus:cli";

const target: string = select({
    message: "Target?",
    choices: ["script", "cli", "api"],
});
```
