---
title: select
description: Read a single choice through tyrus:cli.
---

# select

`select` lets the user choose one string from a list.

```tyrus
import { select } from "tyrus:cli";

const target: string = select({
    message: "Target?",
    choices: ["script", "cli", "api"],
});
```

## Signature

<SignatureBlock>select(options: SelectOptions): string</SignatureBlock>
